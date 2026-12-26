# Smart home: Home Assistant or one API per brand (JAR-535)

Checked on 2026-12-26 against the publishers' pages and, for Home Assistant, its documentation and the source of release 2026.12.3 (the `master` branch of `home-assistant/core`). Nothing was run: no Home Assistant server, no device. It is a lead for the team, not a decision.

## Recommendation

**Go through Home Assistant, first as a connection** ([ADR-0102](../decisions/ADR-0102-connections.md)) to its « Device control » MCP server, `/api/mcp/assist`, for lights only (JAR-554). No plugin and no code per brand. The connection does not limit itself to lights: the owner does, by unexposing everything else.

Three conditions, the first two to settle before JAR-554:

1. **Jarvis reaches it over HTTPS only.** The usual address on a home network, `http://homeassistant.local` (port 80 on Home Assistant OS since 2026.8, [8123 on Container](https://www.home-assistant.io/integrations/http/)), is refused (see [As a connection](#home-assistant-as-a-connection-of-jarvis)).
2. **Jarvis cannot confirm every sensitive action.** A lock, an alarm or a garage door is safe only while it is not exposed in Home Assistant (see [Sensitive actions](#sensitive-actions)).
3. **Prototype the sign-in and the tools** against a real server: both fit on paper, neither was tried.

| | Home Assistant | One API per brand |
|---|---|---|
| For the user | A server that stays on, then one sign-in | Nothing to install, one account or key press per brand |
| Code in Jarvis | None to try it as a connection | A client per brand: discovery, sign-in, device model, errors |
| Brands | Its integrations, among them Hue, Shelly, TP-Link, Tuya, SmartThings and Netatmo | Only the ones written |
| Local | Depends on each integration | Depends on each brand |
| Sensitive actions | Jarvis sees a tool name and the arguments, not the device's kind | Jarvis knows the kind of each device and can always ask |
| What breaks | Home Assistant's tools and intents | Each vendor's API, terms and price, followed by Jarvis |

What it costs: a user without Home Assistant gets no smart home. It runs on its own system, day and night: Home Assistant OS on a Raspberry Pi 4 or 5 (2 GB or more), a mini PC or a virtual machine (2 GB and 2 virtual processors or more), or its container on Docker. It is not a Windows application ([installation](https://www.home-assistant.io/installation/)).

## Home Assistant's MCP server

Confirmed, from the [MCP Server integration](https://www.home-assistant.io/integrations/mcp_server/) (since 2025.2) and its source ([`mcp_server/http.py`](https://github.com/home-assistant/core/blob/master/homeassistant/components/mcp_server/http.py)):

- Streamable HTTP, at `/api/mcp` (the sets of tools the owner chose) and at one address per set. `/api/mcp/assist` is « Device control »: it reaches only the entities **exposed** to voice assistants, and needs no administrator account.
- `/api/mcp` by default holds every set, among them « Home Assistant », which [performs any action on any entity, exposed or not](https://www.home-assistant.io/integrations/llm/), without asking. **Jarvis must not be given this address.**
- OAuth 2.0 with PKCE and Client ID Metadata Documents, no Dynamic Client Registration.
- « Device control » offers, among others, `intent__HassTurnOn`, `intent__HassTurnOff`, `intent__HassSetPosition`, `light__HassLightSet` (brightness, color) and `homeassistant__GetLiveContext` (the exposed devices, their areas and states). The server receives device and area names, never an id Jarvis would have to invent.

## Home Assistant as a connection of Jarvis

What matches, read in both sources and not tried:

- **The client.** Jarvis signs in with its Client ID Metadata Document when the server says it takes one (ADR-0102), and Home Assistant does ([`login_flow.py`](https://github.com/home-assistant/core/blob/master/homeassistant/components/auth/login_flow.py)).
- **The redirect.** `docs/oauth/client-metadata.json` declares `http://127.0.0.1/callback` and Jarvis listens on a port the system chooses; Home Assistant accepts another loopback port when the request carries PKCE S256 ([`indieauth.py`](https://github.com/home-assistant/core/blob/master/homeassistant/components/auth/indieauth.py)).
- **The metadata document.** Home Assistant downloads it itself: it must be served directly (200, no redirect, under 10 kB), as the raw GitHub address does today. The server needs Internet at sign-in.
- **The issuer.** Home Assistant gives one only when the request's address matches its configured internal or external URL ([troubleshooting](https://www.home-assistant.io/integrations/mcp_server/#troubleshooting)).

What does not:

- **HTTPS.** `ConnectionUrl` takes `https`, or `http` on the loopback only (ADR-0102). The ways to get HTTPS:

  | Way | Cost | Where a command goes |
  |---|---|---|
  | [Home Assistant Link](https://www.home-assistant.io/link/) (`https://<id>.ui.nabu.casa`) | $6.50 or €7.50 a month | Through Nabu Casa's relay, « end-to-end encrypted » according to them ([SniTun](https://github.com/NabuCasa/snitun/)) |
  | The owner's certificate or reverse proxy ([HTTP](https://www.home-assistant.io/integrations/http/)) | A domain name and its setup | Can stay at home |
  | Jarvis accepting `http` on a local address | A new ADR; the token travels in clear on the home network, and the MCP specification [requires HTTPS](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization) for the authorization server | Stays at home |

  Recommended: keep the rule while only the prototype exists. If most users of JAR-554 have a plain local server, decide the third way, or a built-in plugin, on purpose.
- **Without a plugin, no reflex and no list of devices of Jarvis's own.** The model reads the devices with `GetLiveContext`, a tool call more per request. Wiring on and off as reflexes (JAR-554, JAR-532) on a connection's tools is to prototype.

To prototype: the sign-in end to end; the protocol version each side opens with; the number of tokens of the « Device control » tools (past a tenth of the context they are loaded on demand, [ADR-0111](../decisions/ADR-0111-connection-tools-loaded-on-demand.md)); whether Qwen3.5-9B fills `name` and `area` right in French.

## Sensitive actions

The ticket asks that a lock or an alarm be **always confirmed**. Through the connection, that is not guaranteed.

- Every tool of a connection asks by default, and the user may set it to « Toujours » ([ADR-0103](../decisions/ADR-0103-connections-in-functions.md)).
- Home Assistant's tools are verbs, not devices. **`HassTurnOff` on a lock unlocks it**, `HassTurnOn` opens a cover, a garage door included ([`intent/__init__.py`](https://github.com/home-assistant/core/blob/master/homeassistant/components/intent/__init__.py)). One « Toujours » given for the lights therefore covers them, and « turn everything off in the hall » can match an exposed lock. Home Assistant asks for no confirmation of its own.
- A rule of Jarvis cannot make up for it: a call may name a device or an area without saying its kind.
- What is exposed protects, and the owner sets it ([exposing entities](https://www.home-assistant.io/voice_control/voice_remote_expose_devices/)): locks, alarm control panels and scripts are **not** exposed unless added; **covers (garage doors and gates included), switches and scenes are exposed by default** and must be removed: a gate opener wired to a relay is a switch, and a scene may set a lock. New entities of these kinds are exposed as they are added, until the owner turns off « Expose new entities » ([default domains](https://github.com/home-assistant/core/blob/2026.12.3/homeassistant/components/homeassistant/exposed_entities.py)). An exposed script does whatever it does, under its own name.

So: lights first, with a line in the guide telling the user to turn off « Expose new entities » and to expose lights only, checking switches and scenes. Before Jarvis supports locks or alarms, it needs to know each device's kind and to ask whatever the permission: a built-in plugin over Home Assistant's [REST](https://developers.home-assistant.io/docs/api/rest/) or WebSocket API, which gives each entity's domain, or a rule of the permission gate for such a server. Neither is designed here.

## One API per brand

Read from the publisher where its page could be read; the rest comes from Home Assistant's integration pages.

| Brand | Official way for a program | Local or cloud | What Jarvis would take on |
|---|---|---|---|
| Philips Hue | A local API on the bridge and a remote one; [the documentation](https://developers.meethue.com/) is behind a developer account and was **not read** | Local ([integration](https://www.home-assistant.io/integrations/hue/), `local_push`) | A key per bridge, obtained by its button (not confirmed from Signify) |
| Shelly | [Documented local RPC](https://shelly-api-docs.shelly.cloud/gen2/General/Authentication/), digest authentication the owner can turn on | Local | The simplest of the list: discovery and RPC |
| TP-Link Tapo, Kasa | **No public API found** | Local, through [unofficial libraries](https://www.home-assistant.io/integrations/tplink/) that ask the TP-Link account's password for newer devices and, on some firmware, a « Third-Party Compatibility » switch | Following a protocol the vendor changes |
| Tuya (many white-label brands) | [Cloud platform](https://developer.tuya.com/en/docs/iot/membership-service?id=K9m8k45jwvg9j) | Cloud | A developer project per user: the free trial is for individuals or debugging, forbids commercial use, 50 devices of which 10 can be controlled, 26,000 calls a month |
| SmartThings | [REST API](https://developer.smartthings.com/docs/getting-started/authorization-and-permissions); a personal token lasts 24 hours | Cloud | [A paid API plan](https://www.home-assistant.io/integrations/smartthings/), 100,000 calls a month; the same applies through Home Assistant |
| Netatmo | [Netatmo Connect](https://dev.netatmo.com/), OAuth; its pages could not be read | Cloud | An application registered with Netatmo |
| Google Home | [Home APIs](https://developers.home.google.com/apis), for Android and iOS | Not checked | Nothing possible from a desktop application: no SDK nor REST API offered for it |

Not compared: [Matter](https://www.home-assistant.io/integrations/matter/), a local standard across brands. Jarvis would have to be a Matter controller, with the pairing and the radios that implies.

## What stays at home and what goes out

- Jarvis's model and voice stay on the computer in both designs.
- With Home Assistant, a command goes from Jarvis to the server (at home, or through the relay above), then to the device as its integration does: [local or cloud](https://www.home-assistant.io/blog/2016/02/12/classifying-the-internet-of-things/). Hue, Shelly, TP-Link and Matter are local; Tuya, SmartThings and Netatmo go through the vendor's servers.
- With one API per brand, the same split applies, and the vendor's account and tokens live in Jarvis (the system's credential store).
- What `GetLiveContext` returns, names of rooms and devices and their states, is text from outside to Jarvis ([ADR-0030](../decisions/ADR-0030-untrusted-sources-on-the-card.md)): the cards that follow it say so.
