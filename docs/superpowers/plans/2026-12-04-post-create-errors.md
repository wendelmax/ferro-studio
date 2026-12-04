# Post creation error handling

**Issue:** #502

## Goal

Separate failures while creating an item from failures while opening or refreshing it. Once creation succeeds, preserve the created item/project and report later failures in visible status feedback.

## Plan

1. Add regression coverage for project and screen post-create failures, plus resource-library refresh failures that must not be overwritten by success messages.
2. Split create API error handling from post-create initialization/opening for projects and screens.
3. Make workspace refresh report success/failure and preserve library post-create errors after the dialog closes.
4. Run focused/full tests, build, and diff checks; inspect scope before commit.
