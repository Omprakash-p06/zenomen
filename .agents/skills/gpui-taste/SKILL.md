---
name: gpui-taste
description: "Enforce desktop-native design for ZenOmen's future GPUI desktop views, theme, layouts, and interactions. Use when GPUI migration work begins."
---

# GPUI Taste for ZenOmen

Apply these rules to GPUI desktop UI work in ZenOmen. The migration ADR defines the crate and workspace boundaries. Existing Slint views and hardware crates are outside this skill's scope.

## 1. Desktop conventions

- Make every action reachable by keyboard, with visible focus and documented shortcuts.
- Use dense, scannable views with real application data and honest unavailable states.
- Use `ResizableState` for adjustable regions. Avoid fixed panels that cannot adapt.
- Keep navigation persistent, use native window chrome, and avoid oversized panels, decorative badges, and marketing copy.

## 2. Theme tokens

- Read semantic colors from `cx.theme()`. Add a token when needed and avoid raw hex and `rgb(...)` values.
- Use the rem-based scale helpers (`_1`, `_2`, `_3`, `_4`, …) for spacing and sizing.

## 3. Layout

- Put padding on surfaces (`.p_3()`) and spacing between siblings on their parent (`.gap_3()`).
- Avoid nested panels that apply the same inset twice.
- Give scrollable panes `.flex_1().min_h_0().overflow_y_scrollbar()` so Taffy lets the content shrink and scroll.

## 4. Components and interaction

- Reserve `Primary` for the Enter action in a decision area. Use one per decision area.
- Use `Danger` for destructive actions, `Ghost` for quiet toolbar controls, and `Link` for external URLs. Use buttons for in-app commands.
- Render distinct hover, focus, selected, disabled, loading, validation, and danger states.
- Make Escape dismiss the topmost dialog, popover, or sheet and restore focus to its trigger.
- Name the action and object in confirmations, such as `Delete "profile-name"?` with a `Delete` button.

## Verification

- Check changed views for raw colors, arbitrary pixels, and repeated insets.
- Verify scrolling, semantic button roles, keyboard reachability, and all interaction states.
- Test Escape and focus restoration with `gpui_kit::test` when the migration uses gpui-kit.
- Keep the future GPUI crate out of `default-members` while migration is staged, if the migration introduces a workspace.
