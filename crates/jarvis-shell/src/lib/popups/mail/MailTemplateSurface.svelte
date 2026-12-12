<script lang="ts">
  // The e-mail template a plugin shows (JAR-22, the content of JAR-163): one
  // template, its fields to complete in the HUD, and the plugin's own button
  // to open it in the mail application. What the user types stays here: the
  // HUD sends nothing itself, and « Copier le texte » is the only local
  // action.
  import type { Send } from "../../bridge/send";
  import type { MailTemplatePopup as MailTemplateData } from "../../protocol/MailTemplatePopup";
  import type { PluginId } from "../../protocol/PluginId";
  import PopupActions from "../PopupActions.svelte";
  import PopupFrame from "../PopupFrame.svelte";
  import type { FrameMotion } from "../motion";
  import { mailTemplateOf } from "../surface";
  import MailTemplatePopup from "./MailTemplatePopup.svelte";
  import type { FieldValues } from "./template";

  interface Props {
    popup: MailTemplateData;
    pluginId: PluginId;
    send: Send;
    motion: FrameMotion;
    privacy: string | null;
    onclose: () => void;
  }

  let { popup, pluginId, send, motion, privacy, onclose }: Props = $props();

  const template = $derived(mailTemplateOf(popup));
  const templates = $derived([template]);
  let values: FieldValues = $state({});

  function fill(field: string, value: string): void {
    values = { ...values, [field]: value };
  }
</script>

{#snippet actions()}
  <PopupActions actions={popup.actions} {pluginId} {send} />
{/snippet}

<PopupFrame placement="center" title={template.name} {privacy} {motion} {onclose}>
  <MailTemplatePopup
    {templates}
    selectedId={template.id}
    {values}
    onselect={() => {}}
    onfill={fill}
    list={false}
    {actions}
  />
</PopupFrame>
