#!/usr/bin/env python3
"""Gera a biblioteca de sprites e sons do Ferro Studio.

Os sprites são desenhados em SVG e convertidos para PNG com `rsvg-convert`;
os sons são sintetizados aqui mesmo (ondas, ruído e envelopes), sem nenhum
material de terceiros.

Uso: python3 scripts/gerar_biblioteca.py
Grava em crates/ferro-projeto/assets/biblioteca/{sprites,sons}/ e o índice
biblioteca.json com nome e descrição de cada item.
"""

import json
import math
import pathlib
import random
import struct
import subprocess
import wave

RAIZ = pathlib.Path(__file__).resolve().parent.parent / "crates/ferro-projeto/assets/biblioteca"
TAXA = 22050


# ------------------------------------------------------------------ sprites
def svg(largura, altura, corpo):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{largura}" height="{altura}" '
        f'viewBox="0 0 {largura} {altura}">{corpo}</svg>'
    )


def degrade(id_, c1, c2, x2="0", y2="1"):
    return (
        f'<linearGradient id="{id_}" x1="0" y1="0" x2="{x2}" y2="{y2}">'
        f'<stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient>'
    )


def nave(cor_clara, cor_escura):
    return svg(64, 64, f"""
<defs>{degrade('casco', '#ffffff', '#9aa6bf', '1', '0')}{degrade('asa', cor_clara, cor_escura)}
{degrade('vidro', '#bff0ff', '#1d5fa8')}</defs>
<polygon points="32,10 58,46 50,52 32,44 14,52 6,46" fill="url(#asa)" stroke="#1b2333" stroke-width="2"/>
<ellipse cx="32" cy="30" rx="9" ry="22" fill="url(#casco)" stroke="#1b2333" stroke-width="2"/>
<ellipse cx="32" cy="24" rx="5" ry="7" fill="url(#vidro)"/>
<ellipse cx="30" cy="21" rx="1.6" ry="2.4" fill="#fff" opacity=".85"/>
<rect x="27" y="51" width="10" height="5" rx="1" fill="#4a4f5c"/>
<circle cx="8" cy="46" r="3" fill="#ff5050"/><circle cx="56" cy="46" r="3" fill="#ff5050"/>""")


def asteroide(tamanho):
    r = tamanho / 2
    rnd = random.Random(tamanho)
    pontos = []
    for i in range(12):
        a = i / 12 * math.tau
        d = r * (0.78 + rnd.random() * 0.2)
        pontos.append(f"{r + math.cos(a) * d:.1f},{r + math.sin(a) * d:.1f}")
    crateras = "".join(
        f'<circle cx="{r + dx * r:.1f}" cy="{r + dy * r:.1f}" r="{s * r:.1f}" fill="#6b625a"/>'
        for dx, dy, s in [(-0.3, -0.25, 0.18), (0.25, 0.1, 0.13), (-0.1, 0.35, 0.1)]
    )
    return svg(tamanho, tamanho, f"""
<defs><radialGradient id="pedra" cx=".35" cy=".3" r=".8"><stop offset="0" stop-color="#b3a899"/>
<stop offset="1" stop-color="#5e554c"/></radialGradient></defs>
<polygon points="{' '.join(pontos)}" fill="url(#pedra)" stroke="#3d3731" stroke-width="2"/>{crateras}""")


def estrela_pontas(cx, cy, fora, dentro, n=5):
    pts = []
    for i in range(n * 2):
        raio = fora if i % 2 == 0 else dentro
        a = math.radians(i * 180 / n - 90)
        pts.append(f"{cx + math.cos(a) * raio:.1f},{cy + math.sin(a) * raio:.1f}")
    return " ".join(pts)


SPRITES = {
    "nave_azul": ("Nave azul", "Nave vista de cima, apontando para cima (64x64).", nave("#8fb0ff", "#3b55b8")),
    "nave_vermelha": ("Nave vermelha", "Nave vista de cima, apontando para cima (64x64).", nave("#ff9a8f", "#b83b3b")),
    "asteroide_grande": ("Asteroide grande", "Rocha espacial com crateras (64x64).", asteroide(64)),
    "asteroide_pequeno": ("Asteroide pequeno", "Rocha espacial com crateras (32x32).", asteroide(32)),
    "estrela": ("Estrela", "Estrela dourada de cinco pontas (32x32).", svg(32, 32, f"""
<defs>{degrade('ouro', '#fff2a8', '#f0a91e')}</defs>
<polygon points="{estrela_pontas(16, 17, 15, 6.5)}" fill="url(#ouro)" stroke="#b97a0c" stroke-width="1.5"/>""")),
    "moeda": ("Moeda", "Moeda de ouro com brilho (32x32).", svg(32, 32, f"""
<defs>{degrade('moeda', '#ffe680', '#d99a0e')}</defs>
<circle cx="16" cy="16" r="13" fill="url(#moeda)" stroke="#a8730a" stroke-width="2"/>
<circle cx="16" cy="16" r="8.5" fill="none" stroke="#f9d65a" stroke-width="2"/>
<rect x="14.5" y="10" width="3" height="12" rx="1" fill="#a8730a"/>
<ellipse cx="11" cy="10" rx="3" ry="1.6" fill="#fff" opacity=".7"/>""")),
    "coracao": ("Coração", "Coração vermelho, bom para vidas (32x32).", svg(32, 32, f"""
<defs>{degrade('vida', '#ff8a8a', '#d61f2c')}</defs>
<path d="M16 28 C 4 19, 2 11, 8 7 C 12 4.5, 15 6.5, 16 9 C 17 6.5, 20 4.5, 24 7 C 30 11, 28 19, 16 28 Z"
 fill="url(#vida)" stroke="#8f121b" stroke-width="1.5"/>
<ellipse cx="10.5" cy="11" rx="2.6" ry="1.6" fill="#fff" opacity=".7"/>""")),
    "alien": ("Alien", "Criatura verde de três olhos (48x48).", svg(48, 48, f"""
<defs>{degrade('pele', '#9ff58c', '#3c9e2b')}</defs>
<ellipse cx="24" cy="26" rx="18" ry="16" fill="url(#pele)" stroke="#225c18" stroke-width="2"/>
<line x1="16" y1="12" x2="12" y2="4" stroke="#225c18" stroke-width="2"/><circle cx="12" cy="4" r="2.5" fill="#ff6"/>
<line x1="32" y1="12" x2="36" y2="4" stroke="#225c18" stroke-width="2"/><circle cx="36" cy="4" r="2.5" fill="#ff6"/>
<circle cx="15" cy="24" r="4.5" fill="#fff"/><circle cx="24" cy="21" r="5" fill="#fff"/><circle cx="33" cy="24" r="4.5" fill="#fff"/>
<circle cx="15.5" cy="25" r="2" fill="#111"/><circle cx="24.5" cy="22" r="2.2" fill="#111"/><circle cx="33.5" cy="25" r="2" fill="#111"/>
<path d="M17 33 Q 24 38 31 33" fill="none" stroke="#225c18" stroke-width="2"/>""")),
    "bola": ("Bola", "Bola branca com sombra suave (24x24).", svg(24, 24, """
<defs><radialGradient id="b" cx=".35" cy=".3" r=".75"><stop offset="0" stop-color="#fff"/>
<stop offset="1" stop-color="#9aa3b5"/></radialGradient></defs>
<circle cx="12" cy="12" r="10" fill="url(#b)" stroke="#5d6577" stroke-width="1.5"/>""")),
    "raquete": ("Raquete", "Barra para jogos de bola (96x16).", svg(96, 16, f"""
<defs>{degrade('r', '#8fd8ff', '#2a7fc4')}</defs>
<rect x="2" y="2" width="92" height="12" rx="6" fill="url(#r)" stroke="#185a8f" stroke-width="2"/>
<rect x="10" y="4" width="76" height="3" rx="1.5" fill="#fff" opacity=".6"/>""")),
    "tijolo": ("Tijolo", "Bloco para quebrar (48x20).", svg(48, 20, f"""
<defs>{degrade('t', '#ff9b6b', '#c4471d')}</defs>
<rect x="1" y="1" width="46" height="18" rx="3" fill="url(#t)" stroke="#7f2c10" stroke-width="2"/>
<rect x="5" y="4" width="38" height="3" rx="1.5" fill="#fff" opacity=".45"/>""")),
    "personagem": ("Personagem", "Herói simples de frente (32x48).", svg(32, 48, f"""
<defs>{degrade('roupa', '#7fb2ff', '#2f5fb8')}</defs>
<circle cx="16" cy="11" r="8" fill="#f2c79b" stroke="#8a5a32" stroke-width="1.5"/>
<path d="M8 9 Q 16 0 24 9 Q 16 6 8 9 Z" fill="#5a3418"/>
<circle cx="13" cy="11" r="1.3" fill="#222"/><circle cx="19" cy="11" r="1.3" fill="#222"/>
<rect x="8" y="19" width="16" height="16" rx="4" fill="url(#roupa)" stroke="#1f3f7a" stroke-width="1.5"/>
<rect x="9" y="35" width="5" height="11" rx="2" fill="#3a3a48"/><rect x="18" y="35" width="5" height="11" rx="2" fill="#3a3a48"/>
<rect x="3" y="21" width="5" height="11" rx="2.5" fill="#f2c79b"/><rect x="24" y="21" width="5" height="11" rx="2.5" fill="#f2c79b"/>""")),
    "arvore": ("Árvore", "Árvore para cenários (48x64).", svg(48, 64, """
<rect x="20" y="40" width="8" height="22" rx="2" fill="#7a4a24" stroke="#4a2b12" stroke-width="1.5"/>
<circle cx="24" cy="24" r="16" fill="#3f9e45" stroke="#226628" stroke-width="2"/>
<circle cx="13" cy="32" r="10" fill="#47ad4d" stroke="#226628" stroke-width="2"/>
<circle cx="35" cy="32" r="10" fill="#47ad4d" stroke="#226628" stroke-width="2"/>
<circle cx="18" cy="18" r="4" fill="#7fd385" opacity=".7"/>""")),
    "nuvem": ("Nuvem", "Nuvem branca para o céu (64x32).", svg(64, 32, """
<g fill="#fff" stroke="#c7d3e3" stroke-width="1.5">
<circle cx="20" cy="20" r="10"/><circle cx="34" cy="14" r="12"/><circle cx="48" cy="20" r="10"/>
<rect x="18" y="18" width="32" height="12" rx="6" stroke="none"/></g>""")),
    "chao": ("Chão", "Bloco de grama e terra, encaixa lado a lado (32x32).", svg(32, 32, """
<rect width="32" height="32" fill="#9a6235"/>
<rect width="32" height="9" fill="#58b84a"/><path d="M0 9 Q 4 12 8 9 T 16 9 T 24 9 T 32 9 V 9 Z" fill="#58b84a"/>
<rect y="0" width="32" height="3" fill="#7fd36e"/>
<circle cx="8" cy="20" r="2" fill="#7c4b27"/><circle cx="22" cy="25" r="2.5" fill="#7c4b27"/><circle cx="26" cy="15" r="1.5" fill="#7c4b27"/>""")),
    "chave": ("Chave", "Chave dourada (32x32).", svg(32, 32, f"""
<defs>{degrade('ch', '#ffe680', '#c98a0b')}</defs>
<circle cx="10" cy="16" r="7" fill="none" stroke="url(#ch)" stroke-width="4"/>
<rect x="16" y="14" width="14" height="4" rx="1" fill="url(#ch)"/>
<rect x="24" y="18" width="3" height="5" fill="url(#ch)"/><rect x="28" y="18" width="2.5" height="4" fill="url(#ch)"/>""")),
    "bau": ("Baú", "Baú de tesouro fechado (48x40).", svg(48, 40, f"""
<defs>{degrade('madeira', '#c98a4b', '#7a4a1e')}</defs>
<rect x="3" y="14" width="42" height="24" rx="3" fill="url(#madeira)" stroke="#4a2b0e" stroke-width="2"/>
<path d="M3 16 Q 24 0 45 16 Z" fill="url(#madeira)" stroke="#4a2b0e" stroke-width="2"/>
<rect x="3" y="15" width="42" height="4" fill="#d9a520"/>
<rect x="20" y="17" width="8" height="10" rx="1.5" fill="#f2c94c" stroke="#8a6410" stroke-width="1.5"/>""")),
    "bandeira": ("Bandeira", "Bandeira de chegada (32x48).", svg(32, 48, """
<rect x="4" y="4" width="3" height="42" rx="1" fill="#6b6f7a"/>
<path d="M7 6 L 28 12 L 7 20 Z" fill="#e8483a" stroke="#9c2419" stroke-width="1.5"/>
<rect x="1" y="44" width="10" height="3" rx="1" fill="#4a4d55"/>""")),
}


# ------------------------------------------------------------------- sons
def envelope(i, total, ataque=0.005, soltura=0.05):
    t = i / TAXA
    fim = total / TAXA
    a = min(1.0, t / ataque) if ataque > 0 else 1.0
    s = min(1.0, (fim - t) / soltura) if soltura > 0 else 1.0
    return max(0.0, min(a, s))


def tom(freq_ini, freq_fim, duracao, forma="seno", volume=0.5, ataque=0.005, soltura=0.05):
    total = int(duracao * TAXA)
    fase = 0.0
    amostras = []
    for i in range(total):
        f = freq_ini + (freq_fim - freq_ini) * i / total
        fase += math.tau * f / TAXA
        if forma == "seno":
            v = math.sin(fase)
        elif forma == "quadrada":
            v = 1.0 if math.sin(fase) >= 0 else -1.0
        else:  # serra
            v = 2.0 * ((fase / math.tau) % 1.0) - 1.0
        amostras.append(v * volume * envelope(i, total, ataque, soltura))
    return amostras


def ruido(duracao, volume=0.5, brilho=0.5, decaimento=3.0, semente=1):
    rnd = random.Random(semente)
    total = int(duracao * TAXA)
    corte = 150 * 60 ** brilho
    alfa = 1 - math.exp(-math.tau * corte / TAXA)
    baixo = 0.0
    amostras = []
    for i in range(total):
        baixo += alfa * (rnd.uniform(-1, 1) - baixo)
        queda = math.exp(-decaimento * i / total)
        amostras.append(baixo * volume * 2.5 * queda * envelope(i, total, 0.002, 0.03))
    return amostras


def juntar(*partes):
    total = max(len(p) for p in partes)
    return [sum(p[i] for p in partes if i < len(p)) for i in range(total)]


def em_sequencia(*partes):
    saida = []
    for p in partes:
        saida.extend(p)
    return saida


def notas(lista, duracao, forma="quadrada", volume=0.3):
    return em_sequencia(*(tom(f, f, duracao, forma, volume, 0.004, 0.03) for f in lista))


SONS = {
    "moeda": ("Moeda", "Duas notas agudas, ao pegar um item.", notas([988, 1319], 0.08, "quadrada", 0.25)),
    "pulo": ("Pulo", "Subida rápida de tom.", tom(300, 750, 0.18, "quadrada", 0.25)),
    "laser": ("Laser", "Tiro que desce de tom.", tom(1400, 250, 0.16, "serra", 0.25)),
    "explosao": ("Explosão", "Estrondo de ruído grave.", juntar(ruido(0.9, 0.6, 0.25, 4.0), tom(110, 40, 0.6, "seno", 0.4, 0.002, 0.3))),
    "dano": ("Dano", "Batida descendente, ao perder vida.", juntar(tom(400, 120, 0.25, "quadrada", 0.25), ruido(0.15, 0.3, 0.5, 6.0, 2))),
    "power_up": ("Power-up", "Arpejo subindo, ao ganhar um poder.", notas([523, 659, 784, 1047, 1319], 0.06, "quadrada", 0.22)),
    "fim_de_jogo": ("Fim de jogo", "Notas descendo devagar.", notas([523, 440, 349, 262], 0.22, "quadrada", 0.22)),
    "vitoria": ("Vitória", "Fanfarra curta.", em_sequencia(notas([523, 523, 523], 0.1, "quadrada", 0.22), tom(784, 784, 0.45, "quadrada", 0.22, 0.004, 0.2))),
    "clique": ("Clique", "Toque curto para botões e menus.", tom(1800, 1200, 0.03, "seno", 0.4, 0.001, 0.02)),
    "passo": ("Passo", "Passo abafado.", ruido(0.08, 0.5, 0.15, 8.0, 3)),
    "bipe": ("Bipe", "Bipe de aviso.", tom(880, 880, 0.12, "seno", 0.4)),
    "motor": ("Motor", "Chiado contínuo de motor; toque em repetição.", ruido(1.5, 0.35, 0.45, 0.0, 4)),
}


def gravar_wav(caminho, amostras):
    with wave.open(str(caminho), "wb") as arquivo:
        arquivo.setnchannels(1)
        arquivo.setsampwidth(2)
        arquivo.setframerate(TAXA)
        arquivo.writeframes(b"".join(struct.pack("<h", int(max(-1.0, min(1.0, v)) * 32000)) for v in amostras))


def main():
    (RAIZ / "sprites").mkdir(parents=True, exist_ok=True)
    (RAIZ / "sons").mkdir(parents=True, exist_ok=True)
    indice = {"sprites": [], "sons": []}
    for nome, (titulo, descricao, desenho) in SPRITES.items():
        destino = RAIZ / "sprites" / f"{nome}.png"
        subprocess.run(["rsvg-convert", "-o", str(destino)], input=desenho.encode(), check=True)
        indice["sprites"].append({"arquivo": f"{nome}.png", "nome": titulo, "descricao": descricao})
    for nome, (titulo, descricao, amostras) in SONS.items():
        gravar_wav(RAIZ / "sons" / f"{nome}.wav", amostras)
        indice["sons"].append({"arquivo": f"{nome}.wav", "nome": titulo, "descricao": descricao})
    (RAIZ / "biblioteca.json").write_text(json.dumps(indice, ensure_ascii=False, indent=2) + "\n")
    print(f"{len(SPRITES)} sprites e {len(SONS)} sons em {RAIZ}")


if __name__ == "__main__":
    main()
