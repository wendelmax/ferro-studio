//! Sessão de programa em memória e mutações de referências/estado na IDE.

use super::super::*;
use super::info::{ProgramaInfo, ProgramaReferenceEdit, info};
use super::manifest::{
    diagnostic_error, edit_reference, effective_initial, load_workspace_programa, no_programa,
    project_for_key,
};
use ferro_projeto::project::ProjectKind;
use ferro_service::programa::{Programa, load_programa};

#[derive(Default)]
pub(in crate::workspace) struct ProgramaSession {
    pub(super) initial: Option<String>,
    pub(super) closed: BTreeSet<String>,
}

impl WorkspaceSession {
    pub(super) fn with_programa<T>(
        &self,
        id: &str,
        edit: impl FnOnce(&Path, &Path, Programa, &mut ProgramaSession) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let root = state
            .roots
            .get(id)
            .cloned()
            .ok_or("Esta pasta não está mais aberta.")?;
        let Some((path, programa)) = load_workspace_programa(&root)? else {
            return Ok(None);
        };
        edit(
            &root,
            &path,
            programa,
            state.programas.entry(id.to_owned()).or_default(),
        )
        .map(Some)
    }

    pub(in crate::workspace) fn set_programa_initial(
        &self,
        id: &str,
        key: &str,
    ) -> Result<ProgramaInfo, String> {
        self.with_programa(id, |_, path, programa, state| {
            if project_for_key(&programa, key)?.manifest.kind == ProjectKind::Library {
                return Err("Uma biblioteca não pode ser o projeto de partida.".into());
            }
            state.initial = Some(key.into());
            Ok(info(path, &programa, state))
        })?
        .ok_or_else(no_programa)
    }

    pub(in crate::workspace) fn set_programa_closed(
        &self,
        id: &str,
        key: &str,
        closed: bool,
    ) -> Result<ProgramaInfo, String> {
        self.with_programa(id, |_, path, programa, state| {
            project_for_key(&programa, key)?;
            if closed {
                state.closed.insert(key.into());
            } else {
                state.closed.remove(key);
            }
            Ok(info(path, &programa, state))
        })?
        .ok_or_else(no_programa)
    }

    pub(in crate::workspace) fn edit_programa_reference(
        &self,
        id: &str,
        key: &str,
        reference: &str,
        manifest_path: &str,
        add: bool,
    ) -> Result<ProgramaReferenceEdit, String> {
        self.with_programa(id, |root, path, programa, state| {
            let stale = || "O manifesto deste projeto mudou. Atualize o Explorador antes de alterar as referências.".to_string();
            let project = project_for_key(&programa, key).map_err(|_| stale())?;
            let relative = project
                .path
                .strip_prefix(&programa.root)
                .expect("projeto validado");
            let checked = checked_file(root, relative, false).map_err(|_| stale())?;
            let expected = manifest_path.replace('\\', "/");
            // O editor bloqueou este arquivo, não qualquer manifesto que
            // a chave possa apontar depois de uma edição do .programa.
            if checked_file(root, Path::new(&expected), false).map_err(|_| stale())? != checked {
                return Err(stale());
            }
            project_for_key(&programa, reference)?;
            let source = fs::read_to_string(checked).map_err(|error| error.to_string())?;
            let updated = edit_reference(&source, reference, add)?;
            let written = write_relative_file(root, relative, &updated)
                .and_then(|()| load_programa(root).map_err(|_| diagnostic_error(root)));
            match written {
                Ok(programa) => Ok(ProgramaReferenceEdit {
                    info: info(path, &programa, state),
                    source: updated,
                }),
                Err(error) => {
                    write_relative_file(root, relative, &source).map_err(|restore| {
                        format!("{error}\nNão foi possível restaurar o manifesto: {restore}")
                    })?;
                    Err(error)
                }
            }
        })?
        .ok_or_else(no_programa)
    }

    /// O caminho de IPC precisa ser o manifesto único da própria raiz aberta.
    pub(crate) fn programa_for_run(
        &self,
        id: &str,
        relative: &str,
    ) -> Result<(PathBuf, Programa), String> {
        self.with_programa(id, |root, path, mut programa, state| {
            if checked_file(root, Path::new(relative), false)? != path {
                return Err("Escolha o .programa da pasta aberta.".into());
            }
            programa.initial = effective_initial(&programa, state).to_owned();
            Ok((path.to_path_buf(), programa))
        })?
        .ok_or_else(no_programa)
    }

    pub(crate) fn programa_for_cargo(&self, id: &str, relative: &str) -> Result<Programa, String> {
        let (_, programa) = self.programa_for_run(id, relative)?;
        if programa.initial_project().manifest.kind == ProjectKind::Game {
            return Err("Executar como Rust pelo workspace Cargo não está disponível quando a partida é Jogo. Use a VM ou exporte o jogo nativo para Macroquad.".into());
        }
        Ok(programa)
    }
}
