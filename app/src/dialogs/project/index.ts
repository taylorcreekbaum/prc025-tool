// Project-level dialogs register themselves here.
//
// This module is loaded once at start-up (from main.tsx). Fill the two
// toolbar slots; until then the placeholders in ../placeholders.tsx open:
//
//   import { registerProjectDialog } from "../registry";
//   import { ProjectInfoDialog } from "./ProjectInfoDialog";
//   registerProjectDialog("projectInfo", ProjectInfoDialog);
//   registerProjectDialog("studySettings", StudySettingsDialog);
export {};
