# Dialog cancel and focus lifecycle

**Issue:** #503

## Goal

Make cancellation predictable for file, screen, project, and resource library dialogs. Cancel/Escape must preserve workspace state, preview audio must stop for every library close path, and pending work must not be dismissed or duplicated.

## Plan

1. Add regression checks for opener focus restoration, library audio cleanup on Escape, native picker cancellation, and pending-operation guards.
2. Track each dialog opener and distinguish cancelled closes from successful creation/addition.
3. Guard cancellation while create/library operations are pending; keep native file picker cancellation side-effect free.
4. Run focused/full tests, build, and diff checks, then review the final changes.
