import type { LucideIcon } from "lucide-react";
import { CalendarDays, MessageSquare, Settings } from "lucide-react";
import type { ReactNode } from "react";
import { CATEGORIES, PROJECTS } from "../data/sample";
import type { View } from "../view";

interface SidebarProps {
  view: View;
  onNavigate: (view: View) => void;
}

export function Sidebar({ view, onNavigate }: SidebarProps) {
  return (
    <nav className="flex w-56 shrink-0 flex-col gap-0.5 overflow-y-auto border-r border-line p-2">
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
          <div className="px-2.5 pt-5 pb-1 text-xs text-faint">{category}</div>
          {PROJECTS.filter((project) => project.category === category).map((project) => (
            <NavItem
              key={project.id}
              icon={project.icon}
              iconColor={project.color}
              active={view.kind === "project" && view.id === project.id}
              onClick={() => onNavigate({ kind: "project", id: project.id })}
              trailing={project.examInDays !== null ? `${project.examInDays}d` : null}
            >
              {project.name}
            </NavItem>
          ))}
        </div>
      ))}
    </nav>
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
      {trailing && <span className="font-mono text-[11px] text-faint">{trailing}</span>}
    </button>
  );
}
