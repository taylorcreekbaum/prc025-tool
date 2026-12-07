// Toolbar and interface icons: 16 px line drawings, inline SVG, coloured by
// the surrounding text colour.
import type { ReactNode } from "react";

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      className="icon"
      width={16}
      height={16}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.3}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

const path = (d: string) => () => (
  <Icon>
    <path d={d} />
  </Icon>
);

export const NewIcon = path("M4 1.5h5l3 3v10H4z M9 1.5v3h3");
export const OpenIcon = path("M1.5 12.5v-9h4L7 5h6v2 M1.5 12.5 4 7h10.5L12 12.5z");
export const SaveIcon = path("M2.5 2.5h8.5l2.5 2.5v8.5h-11z M5 2.5V6h5V2.5 M4.5 13.5V9h7v4.5");
export const SaveAsIcon = path("M7 13.5H2.5v-11H10l2.5 2.5V7 M5 2.5V6h4V2.5 M9 14l.6-2.3 4-4 1.7 1.7-4 4z");
export const ExamplesIcon = path(
  "M8 4.5c-1.5-1-3.5-1.3-5.5-1v9c2-.3 4 0 5.5 1 1.5-1 3.5-1.3 5.5-1v-9c-2-.3-4 0-5.5 1z M8 4.5v9",
);
export const UndoIcon = path("M5.5 3l-3 3 3 3 M2.5 6h7a3.5 3.5 0 0 1 0 7H6");
export const RedoIcon = path("M10.5 3l3 3-3 3 M13.5 6h-7a3.5 3.5 0 0 0 0 7H10");
export const RotateIcon = path("M13 8a5 5 0 1 1-1.5-3.6 M13.5 1.8v3h-3");
export const DeleteIcon = path("M2.5 4h11 M6 4V2.5h4V4 M4 4l.7 9.5h6.6L12 4 M6.7 6.5V11 M9.3 6.5V11");
export const ZoomInIcon = path("M11.5 7A4.5 4.5 0 1 1 2.5 7a4.5 4.5 0 0 1 9 0z M10.3 10.3l3.2 3.2 M5 7h4 M7 5v4");
export const ZoomOutIcon = path("M11.5 7A4.5 4.5 0 1 1 2.5 7a4.5 4.5 0 0 1 9 0z M10.3 10.3l3.2 3.2 M5 7h4");
export const FitIcon = path("M2.5 6V2.5H6 M10 2.5h3.5V6 M13.5 10v3.5H10 M6 13.5H2.5V10 M6 6h4v4H6z");
export const MinimapIcon = path("M2 3.5 6 2l4 1.5L14 2v10.5L10 14l-4-1.5L2 14z M6 2v10.5 M10 3.5V14");
export const InfoIcon = path("M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0z M8 7.3v3.9 M8 4.8v.1");
export const SettingsIcon = path(
  "M2.5 4.5h5 M11 4.5h2.5 M2.5 8H5 M8.5 8h5 M2.5 11.5h6 M12 11.5h1.5 M9.25 4.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0z M8.5 8A1.75 1.75 0 1 1 5 8a1.75 1.75 0 0 1 3.5 0z M12 11.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0z",
);
export const SunIcon = path(
  "M11 8a3 3 0 1 1-6 0 3 3 0 0 1 6 0z M8 1.5V3 M8 13v1.5 M1.5 8H3 M13 8h1.5 M3.4 3.4l1.1 1.1 M11.5 11.5l1.1 1.1 M3.4 12.6l1.1-1.1 M11.5 4.5l1.1-1.1",
);
export const MoonIcon = path("M13.5 9.5A5.5 5.5 0 1 1 6.5 2.5a4.5 4.5 0 0 0 7 7z");
export const ChevronDownIcon = path("M4 6l4 4 4-4");
export const ChevronUpIcon = path("M4 10l4-4 4 4");
export const PropertiesIcon = path("M3 2.5h10v11H3z M5.5 5.5h5 M5.5 8h5 M5.5 10.5h3");
export const DuplicateIcon = path("M5.5 5.5h8v8h-8z M10.5 5.5v-3h-8v8h3");
export const PasteIcon = path("M5.5 3h-2v11h9V3h-2 M5.5 2h5v2.5h-5z");
export const SelectAllIcon = path("M2.5 2.5h11v11h-11z M5.5 5.5h5v5h-5z");
