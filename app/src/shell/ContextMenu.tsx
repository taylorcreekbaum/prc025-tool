// Right-click menus of the canvas: component, wire and empty canvas.
import { fitToWindow, focusCanvas } from "../canvas/bridge";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { pasteClipboard } from "./commands";
import { DeleteIcon, DuplicateIcon, FitIcon, PasteIcon, PropertiesIcon, RotateIcon, SelectAllIcon } from "./icons";
import { Menu, type MenuEntry } from "./Menu";
import { shortcutLabel } from "./platform";

export function ContextMenu() {
  const menu = useUi((state) => state.contextMenu);
  const hasClipboard = useEditor((state) => state.clipboard !== null);
  const selectedNodes = useEditor((state) => state.selection.nodes.size);
  const isEmpty = useEditor((state) => state.project.nodes.length === 0);
  if (!menu) return null;

  let label: string;
  let entries: MenuEntry[];
  if (menu.target.kind === "node") {
    const nodeId = menu.target.id;
    label = "Component";
    entries = [
      {
        id: "properties",
        label: "Properties",
        icon: <PropertiesIcon />,
        shortcut: "Enter",
        disabled: selectedNodes > 1,
        onSelect: () => ui().openDialog({ kind: "component", nodeId }),
      },
      { kind: "separator", id: "s1" },
      { id: "rotate", label: "Rotate", icon: <RotateIcon />, shortcut: "R", onSelect: () => editor().rotateSelection() },
      {
        id: "duplicate",
        label: "Duplicate",
        icon: <DuplicateIcon />,
        shortcut: shortcutLabel("Mod+D"),
        onSelect: () => editor().duplicate(),
      },
      { kind: "separator", id: "s2" },
      {
        id: "delete",
        label: "Delete",
        icon: <DeleteIcon />,
        shortcut: shortcutLabel("Delete"),
        onSelect: () => editor().deleteSelection(),
      },
    ];
  } else if (menu.target.kind === "edge") {
    label = "Wire";
    entries = [
      {
        id: "delete",
        label: "Delete",
        icon: <DeleteIcon />,
        shortcut: shortcutLabel("Delete"),
        onSelect: () => editor().deleteSelection(),
      },
    ];
  } else {
    const at = menu.flow;
    label = "Diagram";
    entries = [
      {
        id: "paste",
        label: "Paste",
        icon: <PasteIcon />,
        shortcut: shortcutLabel("Mod+V"),
        disabled: !hasClipboard,
        onSelect: () => pasteClipboard(at),
      },
      {
        id: "select-all",
        label: "Select all",
        icon: <SelectAllIcon />,
        shortcut: shortcutLabel("Mod+A"),
        disabled: isEmpty,
        onSelect: () => editor().selectAll(),
      },
      { kind: "separator", id: "s1" },
      { id: "fit", label: "Fit to window", icon: <FitIcon />, disabled: isEmpty, onSelect: fitToWindow },
    ];
  }

  return (
    <Menu
      label={label}
      testId="context-menu"
      x={menu.x}
      y={menu.y}
      entries={entries}
      onClose={() => {
        ui().closeContextMenu();
        focusCanvas();
      }}
    />
  );
}
