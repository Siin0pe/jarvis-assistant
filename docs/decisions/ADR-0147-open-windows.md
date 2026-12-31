# ADR-0147: Jarvis knows the windows the user has open, and looks past its own

- Status: Proposed; how point 3 matches a name and point 1 reads a title are superseded by [ADR-0199](ADR-0199-application-opened-by-its-exact-name.md); point 6 superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Date: 2026-12-24
- Ticket: JAR-527
- Completes: [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md) (the system plugin's tools), [ADR-0137](ADR-0137-one-crate-for-the-computer.md) (the crate for the computer)

## Context

Asked whether two applications of the taskbar were open, Jarvis answered that it saw neither, then announced a step and stopped. Four causes:

- `system.programs` lists processes by memory: no window, no title, and an application out of the 30 largest is missing.
- `system.open_app` reads the `.lnk` files of the Start menu. An application of the Microsoft Store has none, and one already open was started again rather than shown.
- `screen.look` captures the monitor. While the user talks to Jarvis its own window is in front, and it often hides everything else.
- « Je vais essayer… » after a tool that only read was a normal end of turn: only a change said to be done was asked again (JAR-502).

## Decision

1. **`jarvis-desktop` lists the windows the taskbar shows** (`open_windows`, from the front to the back) and brings one to the front (`raise_window`). A window is kept when it is visible, titled, not a tool window or another's dialog, and not hidden by the system (`DWMWA_CLOAKED`: a Store application at rest, another virtual desktop). Its application is the one the menu shows for its process's application user model ID, when it has a package (`GetApplicationUserModelId`, JAR-648: Paint's program calls itself « mspaint.exe »), else the `FileDescription` of its program, as the Task Manager shows it, and the end of the title for a Store application, whose frame belongs to `ApplicationFrameHost`; the type says which (`AppName`).
2. **`system.programs` gives the open windows first**, 30 at most with 100 letters of title (proposed), Jarvis's own left out, then the processes as before. The titles are text from outside: the output was already `untrustedOutput`. No title is logged.
3. **`system.open_app` brings an open application to the front** instead of starting it again. A window is taken for an application when both are heard the same, or when it holds the name asked in whole words, no other application of the menu is closer, and no window of another application does as well. A packaged window is also known by what its program says of itself, unless the menu gives its name to another application than the one asked. A name read in a title is only compared whole, as a mail's sender may write it, and the answer never repeats it: the tool's output is not marked untrusted. A dialog the window owns counts as the window. When the system keeps the window behind, or the program in front does not answer within 500 ms (1 s for a minimized window, half of it to restore it, proposed), the answer says that the application is open and its window did not come: it is opened again only when the window was closed meanwhile and no other of its windows is open (`RaiseOutcome`, JAR-648). Windows refuses the front to a background process: the plugin sends an empty mouse event first, which makes it the last to have had an input, one of the conditions of `SetForegroundWindow`, and attaches its input to the program in front only when that is refused.
4. **The Store's applications come from the shell's applications folder** (`FOLDERID_AppsFolder`), those with an application user model ID of a package only; the Start menu's shortcuts win over one of the same name. They are started by `IApplicationActivationManager`, from the ID the shell listed, and any application is let come to the front (`AllowSetForegroundWindow`): ADR-0092's rule holds, a name only picks one of the applications listed.
5. **When Jarvis's window covers a screen, the look captures the window behind it**, and the text before the image says so and names the application. « Covers » is 90 % of the screen without the taskbar (proposed). Anything else visible on that screen, and the monitor is captured as before; so it is when the window behind gives no frame within 2 s (proposed). When Jarvis's window has the focus, the active screen is that of the window used before it, a window kept above the others counting only when there is no other.
6. **After tools that only read, an answer whose last sentence announces a step is asked again once**, as a change said to be done is: the second try counts only for the tool it calls, else Jarvis says it has not done it.

## Consequences

- The model reads the titles of the open windows when it lists the programs: a page's or a mail's name may be in one. They stay on the computer with the local model, like the rest of a tool's result.
- `jarvis-screen` depends on `jarvis-desktop`; `winsafe` and a few features of `windows` join `jarvis-desktop`.
- Linux and macOS say that the list is not available, and open applications as before. Wayland gives no program the list of the others' windows.
- When several windows are behind Jarvis's, the look shows the front one only, the last one used; `system.programs` names them all. A zone is then in that window's pixels.
- Limits: a window on another virtual desktop is not listed; an application without a package whose program names itself otherwise than the menu does is started again. A browser may stop drawing a window hidden whole: its last image is then what is captured.
- Clicking and typing in another application's page stays out (JAR-528).

## Rejected

- **Opening the application again when its window stays behind**, for one that runs once only to come forward by itself: those that do not, the calculator and Paint among them, opened a second copy, and Jarvis said it had opened it (JAR-648).
- **Excluding Jarvis's window from every capture** (`WDA_EXCLUDEFROMCAPTURE`): the user's own screenshots and recordings would lose it too.
- **`x-win` 5.8** for the windows: it asks for another major version of `windows`, so a second copy of it in the build. `winsafe` 0.0.29 is in the lock file already, and leaves the crate no `unsafe` for this need.
- **`explorer shell:AppsFolder\…`** to start a Store application: it reports nothing when it fails.

## Sources

- Windows: [`EnumWindows`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumwindows), [the taskbar's rule for its buttons](https://learn.microsoft.com/en-us/windows/win32/shell/taskbar#managing-taskbar-buttons), [`DWMWA_CLOAKED`](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute), [`SetForegroundWindow`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow), [the empty mouse event in PowerToys](https://github.com/microsoft/PowerToys/blob/main/src/modules/fancyzones/FancyZonesLib/WindowUtils.cpp) (`SwitchToWindow`), [`FOLDERID_AppsFolder`](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid), [`GetApplicationUserModelId`](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getapplicationusermodelid), [`AllowSetForegroundWindow`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-allowsetforegroundwindow), [`ActivateApplication`](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-iapplicationactivationmanager-activateapplication).
