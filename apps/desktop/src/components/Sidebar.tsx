import type { LucideIcon } from "lucide-react";
import { ArrowLeft, CalendarDays, ChevronRight, MessageSquare, Settings } from "lucide-react";
import { useState, type ReactNode } from "react";
import { CATEGORIES, PROJECTS } from "../data/sample";
import { usePanelWidth } from "../lib/usePanelWidth";
import type { View } from "../view";
import { ResizeHandle } from "./ResizeHandle";

interface SidebarProps {
  view: View;
  onNavigate: (view: View) => void;
  canGoBack: boolean;
  onBack: () => void;
}

export function Sidebar({ view, onNavigate, canGoBack, onBack }: SidebarProps) {
  const { width, startDrag } = usePanelWidth("sidebar", 270, 200, 420, "right");
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const toggle = (category: string) =>
    setCollapsed((previous) => {
      const next = new Set(previous);
      if (!next.delete(category)) next.add(category);
      return next;
    });

  return (
    <div className="relative shrink-0 border-r border-line" style={{ width }}>
      <nav className="flex h-full flex-col gap-0.5 overflow-y-auto p-2">
        <button
          type="button"
          onClick={onBack}
          disabled={!canGoBack}
          aria-label="Back"
          className="mb-1 flex size-8 items-center justify-center rounded-md text-muted transition-colors enabled:hover:bg-hover enabled:hover:text-text disabled:text-line-strong"
        >
          <ArrowLeft className="size-4" />
        </button>
        <NavItem icon={CalendarDays} active={view.kind === "plan"} onClick={() => onNavigate({ kind: "plan" })}>
          Plan
        </NavItem>
        <NavItem icon={MessageSquare} active={view.kind === "chat"} onClick={() => onNavigate({ kind: "chat" })}>
          Chat
        </NavItem>
        <NavItem icon={Settings} active={view.kind === "settings"} onClick={() => onNavigate({ kind: "settings" })}>
          Settings
        </NavItem>

        {CATEGORIES.map((category) => (
          <div key={category} className="flex flex-col gap-0.5">
            <button
              type="button"
              onClick={() => toggle(category)}
              className="flex items-center gap-1 px-2.5 pt-5 pb-1 text-left text-xs text-faint transition-colors hover:text-muted"
            >
              {category}
              <ChevronRight
                className={`size-3.5 transition-transform ${collapsed.has(category) ? "" : "rotate-90"}`}
              />
            </button>
            {/* Animating grid rows from 0fr to 1fr slides the list open at its natural height. */}
            <div
              className={`grid transition-[grid-template-rows,opacity] duration-200 ease-out ${
                collapsed.has(category) ? "grid-rows-[0fr] opacity-0" : "grid-rows-[1fr] opacity-100"
              }`}
              inert={collapsed.has(category)}
            >
              <div className="flex min-h-0 flex-col gap-0.5 overflow-hidden">
                {PROJECTS.filter((project) => project.category === category).map((project) => (
                  <NavItem
                    key={project.id}
                    icon={project.icon}
                    iconColor={project.color}
                    active={view.kind === "project" && view.id === project.id}
                    onClick={() => onNavigate({ kind: "project", id: project.id })}
                    trailing={project.exam ? `${project.exam.inDays}d` : null}
                  >
                    {project.name}
                  </NavItem>
                ))}
              </div>
            </div>
          </div>
        ))}
      </nav>
      <ResizeHandle edge="right" onPointerDown={startDrag} />
    </div>
  );
}

interface NavItemProps {
  icon: LucideIcon;
  iconColor?: string;
  active: boolean;
  onClick: () => void;
  trailing?: string | null;
  children: ReactNode;
}

function NavItem({ icon: Icon, iconColor, active, onClick, trailing, children }: NavItemProps) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left transition-colors ${
        active ? "bg-hover text-text" : "text-muted hover:bg-hover hover:text-text"
      }`}
    >
      <Icon className="size-4 shrink-0" style={iconColor ? { color: iconColor } : undefined} />
      <span className="flex-1 truncate">{children}</span>
      {trailing && <span className="font-mono text-xs text-faint">{trailing}</span>}
    </button>
  );
}
