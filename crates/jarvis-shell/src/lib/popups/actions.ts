// The buttons a popup surface carries (JAR-169, ADR-0067): each says what it
// does from its closed role, and runs the plugin's tool through `tool.run`,
// announced and validated like any call. A plugin words nothing here.

import type { PopupAction } from "../protocol/PopupAction";
import type { OfficeApp } from "../protocol/OfficeApp";
import { texts } from "../texts";
import { officeAppNames } from "./office/changes";

/**
 * The button's words, from its role: « Annuler la modification », « Ouvrir le
 * fichier », « Ouvrir dans la messagerie », « Voir dans Word » (or Excel,
 * `PowerPoint`). `app` names the Office application when the surface has one.
 */
export function actionLabel(action: PopupAction, app?: OfficeApp): string {
  switch (action.role) {
    case "undo":
      return texts.popups.file.undo;
    case "open_file":
      return texts.popups.file.open;
    case "open_in_mail":
      return texts.popups.mail.open;
    case "open_in_office":
      return app === undefined ? texts.popups.office.open : texts.popups.office.showIn(officeAppNames[app]);
  }
}
