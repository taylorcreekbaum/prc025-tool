// Component property dialogs register themselves here.
//
// This module is loaded once at start-up (from main.tsx). Import every
// dialog module of this folder and register it against its component type:
//
//   import { registerComponentDialog } from "../registry";
//   import { SyncGeneratorDialog } from "./SyncGeneratorDialog";
//   registerComponentDialog("syncGenerator", SyncGeneratorDialog);
//
// A type with no registration opens GenericDialog.
export {};
