# Fluent catalogue (ADR-0175): the shell's tray menu and tooltip, its notices
# and the start failure window.

## Tray
tray-install = Restart and install
tray-open = Open Jarvis
tray-orb = Orb mode
tray-settings = Settings
tray-quit = Quit Jarvis
tray-listen-active = Pause listening
tray-listen-paused = Resume listening
tray-listen-idle = Listen
tray-tooltip-active = Jarvis · listening
tray-tooltip-paused = Jarvis · listening paused
tray-tooltip-idle = Jarvis · standing by

## Shortcuts
shortcut-refused = The shortcut { $keys } ({ $what }) is held by another application or by the system: choose another one in the settings.
shortcut-invalid = The shortcut { $keys } ({ $what }) is not valid: choose another one in the settings.
shortcut-not-recorded = The shortcut { $keys } works, but it will be lost at the next start.
shortcut-action-wake = wake Jarvis
shortcut-action-pause = pause
shortcut-action-stop = end the conversation
shortcut-key-shift = Shift
shortcut-key-space = Space

## Permissions
permission-value-rules-intro = I no longer read rules on a value.
permission-value-rules-blocked = Blocked tools: { $tools }.
permission-value-rules-ignored = Forgotten permissions: { $tools }.
permission-value-rules-fix = Set them in Fonctions; a tool missing from that page is corrected in permissions.toml, with Jarvis closed.

## Plugins
plugin-refused = I could not load the plugin in the folder { $folder }.
plugin-none = I could not read the plugins' folder.

## Start failure
start-failure-title = Jarvis could not start
start-failure-fix-toml = Fix the line shown below, then start Jarvis again.
start-failure-restart = Start Jarvis again. If the error comes back, reinstall it.
start-failure-detail = Details:

## Local MCP program
local-program-title = Add this program?
local-program-intro = Jarvis will run this program on your computer:
local-program-warning = Its tools will ask before each action. Put keys in the variables, never in the arguments.
local-program-allow = Add
local-program-cancel = Cancel

## Pasted image
save-image = Save the image to attach
