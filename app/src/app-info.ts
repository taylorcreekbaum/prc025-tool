// The name and the version of this application, as it names itself in the
// window title and in the files it writes (`savedBy`, rules, section 20.1).
import manifest from "../package.json";

export const APP_NAME = "PRC-025 Loadability Studio";

/** The version of the application, from its package manifest (the desktop shell carries the same number). */
export const APP_VERSION: string = manifest.version;
