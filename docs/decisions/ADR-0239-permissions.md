# ADR-0239: Permissions

## Decision

Each tool has a permission you choose: Always, Ask or Never. One guard judges every call and runs exactly what it validated. The core writes a receipt after each change. A tool declares its effect: changes, reversible, leaves the computer, when it asks. Sending, sharing or deleting online, emptying a folder and touching a protected folder are asked each time.

## Why

One guard is one place to get right, and the user decides, not the model.

## Safeguards

- No answer, unknown tool or unreadable title: refused. An unreadable effect reads as the most cautious one.
- A tool asked each time offers no Always.
- Never always wins. The model never changes a permission, a rule or a protected folder.
- An identifier used to act comes from a tool result of the request. An old online one serves a lookup only; an old plugin one is confirmed on a card, even on Always.
- Listening delays are confirmed each time; zero and unrepresentable values are refused.
- The model cannot take the stop shortcut by giving its keys to another action.
- A filled folder is deleted only if you allowed it in the settings, asked each time, and goes to the recycle bin.
- Removing a connection forgets its permissions.
