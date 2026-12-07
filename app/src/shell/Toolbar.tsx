// Main toolbar. Every button has an accessible name and a tooltip with its
// shortcut. Clicking with the mouse does not take the keyboard focus away
// from the canvas, so Delete, R and the arrow keys keep working.
import { useRef, useState, useSyncExternalStore, type MouseEvent, type ReactNode } from "react";
import { fitToWindow, zoomIn, zoomOut, zoomToActualSize } from "../canvas/bridge";
import { extraProjectDialogs, subscribeProjectDialogs } from "../dialogs/registry";
import { editor, selectCanRedo, selectCanUndo, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { newProject, openExample, openProject, saveProject, saveProjectAs } from "./commands";
import {
  ChevronDownIcon,
  DeleteIcon,
  ExamplesIcon,
  FitIcon,
  InfoIcon,
  MinimapIcon,
  MoonIcon,
  NewIcon,
  OpenIcon,
  RedoIcon,
  RotateIcon,
  SaveAsIcon,
  SaveIcon,
  SettingsIcon,
  SunIcon,
  UndoIcon,
  ZoomInIcon,
  ZoomOutIcon,
} from "./icons";
import { Menu, type MenuEntry } from "./Menu";
import { ariaShortcut, shortcutLabel } from "./platform";

interface ToolButtonProps {
  id: string;
  label: string;
  /** Shortcut in "Mod+Shift+S" form. */
  shortcut?: string;
  icon: ReactNode;
  /** Text shown beside the icon. */
  text?: string;
  disabled?: boolean;
  pressed?: boolean;
  onClick(event: MouseEvent<HTMLButtonElement>): void;
  hasPopup?: boolean;
  expanded?: boolean;
  children?: ReactNode;
}

const keepFocus = (event: MouseEvent) => event.preventDefault();

function ToolButton({
  id,
  label,
  shortcut,
  icon,
  text,
  disabled,
  pressed,
  onClick,
  hasPopup,
  expanded,
  children,
}: ToolButtonProps) {
  return (
    <button
      type="button"
      className={`tool${text ? " tool-text" : ""}`}
      data-testid={`tool-${id}`}
      title={shortcut ? `${label} (${shortcutLabel(shortcut)})` : label}
      aria-label={label}
      aria-keyshortcuts={shortcut ? ariaShortcut(shortcut) : undefined}
      aria-pressed={pressed}
      aria-haspopup={hasPopup ? "menu" : undefined}
      aria-expanded={hasPopup ? expanded : undefined}
      disabled={disabled}
      onMouseDown={keepFocus}
      onClick={onClick}
    >
      {icon}
      {text && <span className="tool-label">{text}</span>}
      {children}
    </button>
  );
}

const Divider = () => <span className="toolbar-divider" role="separator" aria-orientation="vertical" />;

function ExamplesButton() {
  const examples = useUi((state) => state.examples);
  const [anchor, setAnchor] = useState<{ x: number; y: number } | null>(null);
  const button = useRef<HTMLSpanElement>(null);

  const entries: MenuEntry[] =
    examples.length === 0
      ? [{ id: "examples-empty", label: "No examples yet", disabled: true, onSelect: () => undefined }]
      : examples.map((example) => ({
          id: `example-${example.id}`,
          label: example.title,
          description: example.description,
          onSelect: () => void openExample(example),
        }));

  return (
    <span ref={button} className="toolbar-anchor">
      <ToolButton
        id="examples"
        label="Examples"
        icon={<ExamplesIcon />}
        text="Examples"
        hasPopup
        expanded={anchor !== null}
        onClick={() => {
          const rect = button.current?.getBoundingClientRect();
          setAnchor(anchor ? null : { x: rect?.left ?? 0, y: (rect?.bottom ?? 0) + 2 });
        }}
      >
        <ChevronDownIcon />
      </ToolButton>
      {anchor && (
        <Menu
          label="Examples"
          testId="examples-menu"
          x={anchor.x}
          y={anchor.y}
          entries={entries}
          minWidth={240}
          onClose={() => setAnchor(null)}
        />
      )}
    </span>
  );
}

export function Toolbar() {
  const canUndo = useEditor(selectCanUndo);
  const canRedo = useEditor(selectCanRedo);
  const hasNodeSelection = useEditor((state) => state.selection.nodes.size > 0);
  const hasSelection = useEditor((state) => state.selection.nodes.size + state.selection.edges.size > 0);
  const zoom = useUi((state) => state.zoom);
  const minimap = useUi((state) => state.minimap);
  const theme = useUi((state) => state.theme);
  const moreProjectDialogs = useSyncExternalStore(subscribeProjectDialogs, extraProjectDialogs);

  return (
    <div className="toolbar" role="toolbar" aria-label="Main toolbar" data-testid="toolbar">
      <ToolButton id="new" label="New project" shortcut="Mod+N" icon={<NewIcon />} onClick={() => void newProject()} />
      <ToolButton id="open" label="Open" shortcut="Mod+O" icon={<OpenIcon />} onClick={() => void openProject()} />
      <ToolButton id="save" label="Save" shortcut="Mod+S" icon={<SaveIcon />} onClick={() => void saveProject()} />
      <ToolButton
        id="save-as"
        label="Save as"
        shortcut="Mod+Shift+S"
        icon={<SaveAsIcon />}
        onClick={() => void saveProjectAs()}
      />
      <ExamplesButton />
      <Divider />
      <ToolButton
        id="undo"
        label="Undo"
        shortcut="Mod+Z"
        icon={<UndoIcon />}
        disabled={!canUndo}
        onClick={() => editor().undo()}
      />
      <ToolButton
        id="redo"
        label="Redo"
        shortcut="Mod+Y"
        icon={<RedoIcon />}
        disabled={!canRedo}
        onClick={() => editor().redo()}
      />
      <Divider />
      <ToolButton
        id="rotate"
        label="Rotate"
        shortcut="R"
        icon={<RotateIcon />}
        disabled={!hasNodeSelection}
        onClick={() => editor().rotateSelection()}
      />
      <ToolButton
        id="delete"
        label="Delete"
        shortcut="Delete"
        icon={<DeleteIcon />}
        disabled={!hasSelection}
        onClick={() => editor().deleteSelection()}
      />
      <Divider />
      <ToolButton id="zoom-out" label="Zoom out" icon={<ZoomOutIcon />} onClick={zoomOut} />
      <button
        type="button"
        className="tool tool-zoom"
        data-testid="tool-zoom-reset"
        title="Zoom to 100 %"
        aria-label={`Zoom ${Math.round(zoom * 100)} %. Reset to 100 %`}
        onMouseDown={keepFocus}
        onClick={zoomToActualSize}
      >
        {Math.round(zoom * 100)} %
      </button>
      <ToolButton id="zoom-in" label="Zoom in" icon={<ZoomInIcon />} onClick={zoomIn} />
      <ToolButton id="fit" label="Fit to window" icon={<FitIcon />} onClick={fitToWindow} />
      <ToolButton
        id="minimap"
        label="Overview map"
        icon={<MinimapIcon />}
        pressed={minimap}
        onClick={() => ui().toggleMinimap()}
      />
      <Divider />
      <ToolButton
        id="project-info"
        label="Project information"
        icon={<InfoIcon />}
        text="Project information"
        onClick={() => ui().openDialog({ kind: "projectInfo" })}
      />
      <ToolButton
        id="study-settings"
        label="Study settings"
        icon={<SettingsIcon />}
        text="Study settings"
        onClick={() => ui().openDialog({ kind: "studySettings" })}
      />
      {moreProjectDialogs.map((entry) => (
        <ToolButton
          key={entry.slot}
          id={`project-${entry.slot}`}
          label={entry.button?.label ?? entry.slot}
          icon={entry.button?.icon ?? <InfoIcon />}
          text={entry.button?.label}
          onClick={() => ui().openDialog({ kind: "project", slot: entry.slot })}
        />
      ))}
      <span className="toolbar-spacer" />
      <ToolButton
        id="theme"
        label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
        icon={theme === "dark" ? <SunIcon /> : <MoonIcon />}
        onClick={() => ui().toggleTheme()}
      />
    </div>
  );
}
