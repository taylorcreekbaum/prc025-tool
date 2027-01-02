// Component property dialogs register themselves here.
//
// This module is loaded once at start-up (from main.tsx). Every kind of
// component of the model has its dialog; a kind the engine adds later opens
// GenericDialog until it gets one.
import { registerComponentDialog } from "../registry";
import { BreakerDialog, RelayDialog } from "./devices";
import { AsyncResourceDialog, SyncGeneratorDialog } from "./generators";
import { BusDialog, CtDialog, GridDialog, LineDialog, LoadDialog, ReactiveDeviceDialog, VtDialog } from "./simple";
import { Transformer2WDialog, Transformer3WDialog } from "./transformers";

registerComponentDialog("bus", BusDialog);
registerComponentDialog("grid", GridDialog);
registerComponentDialog("syncGenerator", SyncGeneratorDialog);
registerComponentDialog("asyncResource", AsyncResourceDialog);
registerComponentDialog("reactiveDevice", ReactiveDeviceDialog);
registerComponentDialog("load", LoadDialog);
registerComponentDialog("transformer2W", Transformer2WDialog);
registerComponentDialog("transformer3W", Transformer3WDialog);
registerComponentDialog("line", LineDialog);
registerComponentDialog("breaker", BreakerDialog);
registerComponentDialog("ct", CtDialog);
registerComponentDialog("vt", VtDialog);
registerComponentDialog("relay", RelayDialog);
