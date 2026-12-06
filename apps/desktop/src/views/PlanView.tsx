import { GraduationCap } from "lucide-react";
import { useState } from "react";
import { PROJECTS, SESSIONS, projectById, type Project, type Session } from "../data/sample";
import { addDays, mondayOf, relativeDays, shortDate, startOfToday } from "../lib/dates";
import type { OpenLesson } from "../view";

const WEEKS = 5;
const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MAX_IN_CELL = 3;

interface PlanViewProps {
  onOpenLesson: (lesson: OpenLesson) => void;
}

export function PlanView({ onOpenLesson }: PlanViewProps) {
  const today = startOfToday();
  const firstDay = mondayOf(today);
  const firstOffset = Math.round((firstDay.getTime() - today.getTime()) / 86_400_000);
  const [selected, setSelected] = useState(0);

  const offsets = Array.from({ length: WEEKS * 7 }, (_, index) => firstOffset + index);

  return (
    <div className="flex h-full">
      <section className="flex min-w-0 flex-1 flex-col p-6">
        <h1 className="mb-4 text-xl font-semibold tracking-tight">
          {today.toLocaleDateString("en-GB", { month: "long", year: "numeric" })}
        </h1>
        <div className="grid grid-cols-7 pb-2 text-xs text-faint">
          {WEEKDAYS.map((weekday) => (
            <div key={weekday} className="px-2">
              {weekday}
            </div>
          ))}
        </div>
        <div className="grid flex-1 grid-cols-7 grid-rows-5 overflow-hidden rounded-lg border border-line">
          {offsets.map((offset) => (
            <DayCell
              key={offset}
              offset={offset}
              date={addDays(today, offset)}
              selected={offset === selected}
              onSelect={() => setSelected(offset)}
            />
          ))}
        </div>
      </section>

      <DayAgenda offset={selected} date={addDays(today, selected)} onOpenLesson={onOpenLesson} />
    </div>
  );
}

const examsOn = (offset: number): Project[] => PROJECTS.filter((project) => project.examInDays === offset);
const sessionsOn = (offset: number): Session[] => SESSIONS.filter((session) => session.day === offset);

interface DayCellProps {
  offset: number;
  date: Date;
  selected: boolean;
  onSelect: () => void;
}

function DayCell({ offset, date, selected, onSelect }: DayCellProps) {
  const exams = examsOn(offset);
  const sessions = sessionsOn(offset);
  const hidden = Math.max(0, exams.length + sessions.length - MAX_IN_CELL);

  return (
    <button
      type="button"
      onClick={onSelect}
      className={`flex min-h-0 flex-col gap-1 overflow-hidden border-line p-2 text-left transition-colors [&:not(:nth-child(7n))]:border-r [&:nth-child(n+8)]:border-t ${
        selected ? "bg-hover" : "hover:bg-raised"
      } ${offset < 0 ? "opacity-40" : ""}`}
    >
      <span
        className={`flex size-6 items-center justify-center rounded-full text-xs ${
          offset === 0 ? "bg-text font-medium text-bg" : "text-muted"
        }`}
      >
        {date.getDate()}
      </span>
      {exams.map((project) => (
        <span key={project.id} className="flex items-center gap-1.5 truncate text-xs font-medium">
          <GraduationCap className="size-3.5 shrink-0" style={{ color: project.color }} />
          <span className="truncate">{project.name}</span>
        </span>
      ))}
      {sessions.slice(0, Math.max(0, MAX_IN_CELL - exams.length)).map((session) => (
        <span key={`${session.project}-${session.title}`} className="flex items-center gap-1.5 truncate text-xs text-muted">
          <span className="size-1.5 shrink-0 rounded-full" style={{ background: projectById(session.project).color }} />
          <span className="truncate">{session.title}</span>
        </span>
      ))}
      {hidden > 0 && <span className="text-xs text-faint">+{hidden} more</span>}
    </button>
  );
}

interface DayAgendaProps {
  offset: number;
  date: Date;
  onOpenLesson: (lesson: OpenLesson) => void;
}

function DayAgenda({ offset, date, onOpenLesson }: DayAgendaProps) {
  const exams = examsOn(offset);
  const sessions = sessionsOn(offset);
  const minutes = sessions.reduce((total, session) => total + session.minutes, 0);
  const relative = relativeDays(offset);

  return (
    <aside className="flex w-72 shrink-0 flex-col gap-4 overflow-y-auto border-l border-line p-6">
      <div>
        <h2 className="text-base font-semibold">{shortDate(date)}</h2>
        <p className="text-muted">
          {relative.charAt(0).toUpperCase() + relative.slice(1)}
          {minutes > 0 && ` · ${minutes} min`}
        </p>
      </div>

      {exams.map((project) => (
        <div key={project.id} className="flex items-center gap-2.5 rounded-lg border border-line-strong p-3">
          <GraduationCap className="size-4" style={{ color: project.color }} />
          <span className="font-medium">{project.name} exam</span>
        </div>
      ))}

      {sessions.length > 0 && (
        <div className="flex flex-col overflow-hidden rounded-lg border border-line">
          {sessions.map((session) => {
            const project = projectById(session.project);
            return (
              <button
                type="button"
                key={`${session.project}-${session.title}`}
                onClick={() => onOpenLesson({ project: session.project, title: session.title })}
                className="flex items-start gap-2.5 border-line p-3 text-left transition-colors not-first:border-t hover:bg-hover"
              >
                <span className="mt-1.5 size-2 shrink-0 rounded-full" style={{ background: project.color }} />
                <span className="flex-1">
                  {session.title}
                  <span className="block text-xs text-muted">
                    {project.name} · {session.kind}
                  </span>
                </span>
                <span className="font-mono text-xs text-faint">{session.minutes}m</span>
              </button>
            );
          })}
        </div>
      )}

      {exams.length === 0 && sessions.length === 0 && <p className="text-faint">Nothing planned.</p>}
    </aside>
  );
}
