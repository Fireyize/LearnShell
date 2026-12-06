import { GraduationCap } from "lucide-react";
import { useState } from "react";
import { PROJECTS, SESSIONS, projectById, type Project, type Session } from "../data/sample";
import { addDays, mondayOf, relativeDays, shortDate, startOfToday } from "../lib/dates";
import type { OpenLesson } from "../view";

const WEEKS = 5;
const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MAX_IN_CELL = 4;

/** The project colour mixed into black, for blocks that stay calm on an OLED screen. */
const tint = (color: string, percent: number) => `color-mix(in srgb, ${color} ${percent}%, #000)`;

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
      <section className="flex min-w-0 flex-1 flex-col px-5 py-6">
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

const examsOn = (offset: number): Project[] => PROJECTS.filter((project) => project.exam?.inDays === offset);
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
  // A day with a single entry is painted in its project's colour, so it reads at a glance.
  const entries = [...exams, ...sessions.map((session) => projectById(session.project))];
  const only = entries.length === 1 ? entries[0] : undefined;

  return (
    <button
      type="button"
      onClick={onSelect}
      style={only ? { background: tint(only.color, 26) } : undefined}
      className={`flex min-h-0 flex-col gap-1.5 overflow-hidden border-line p-1.5 text-left transition-[background-color,box-shadow] duration-150 [&:not(:nth-child(7n))]:border-r [&:nth-child(n+8)]:border-t ${
        selected ? "bg-hover shadow-[inset_0_0_0_1px_var(--line-strong)]" : only ? "hover:brightness-125" : "hover:bg-raised"
      } ${offset < 0 ? "opacity-40" : ""}`}
    >
      <span
        className={`flex size-6 shrink-0 items-center justify-center rounded-full text-xs ${
          offset === 0 ? "bg-text font-medium text-bg" : "text-muted"
        }`}
      >
        {date.getDate()}
      </span>
      {exams.map((project) => (
        <span
          key={project.id}
          className="flex items-center gap-1.5 rounded-md px-2 py-1.5 text-xs font-semibold text-bg"
          style={{ background: project.color }}
        >
          <GraduationCap className="size-4 shrink-0" />
          <span className="truncate">{project.name} exam</span>
        </span>
      ))}
      {sessions.slice(0, Math.max(0, MAX_IN_CELL - exams.length)).map((session) =>
        only ? (
          <span key={session.title} className="truncate px-1 text-xs font-medium">
            {session.title}
          </span>
        ) : (
          <span
            key={`${session.project}-${session.title}`}
            className="truncate rounded-md px-2 py-1.5 text-xs font-medium"
            style={{ background: tint(projectById(session.project).color, 30) }}
          >
            {session.title}
          </span>
        ),
      )}
      {hidden > 0 && <span className="px-1 text-xs text-faint">+{hidden} more</span>}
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
    <aside className="flex w-72 shrink-0 flex-col gap-3 overflow-y-auto border-l border-line p-6">
      <div className="mb-1">
        <h2 className="text-base font-semibold">{shortDate(date)}</h2>
        <p className="text-muted">
          {relative.charAt(0).toUpperCase() + relative.slice(1)}
          {minutes > 0 && ` · ${minutes} min`}
        </p>
      </div>

      {exams.map((project) => (
        <ExamCard key={project.id} project={project} />
      ))}

      {sessions.map((session) => {
        const project = projectById(session.project);
        return (
          <button
            type="button"
            key={`${session.project}-${session.title}`}
            onClick={() => onOpenLesson({ project: session.project, title: session.title })}
            className="flex items-start gap-2.5 rounded-lg p-3 text-left transition hover:brightness-125"
            style={{ background: tint(project.color, 26) }}
          >
            <span className="flex-1">
              {session.title}
              <span className="block text-xs text-muted">
                {project.name} · {session.kind}
              </span>
            </span>
            <span className="font-mono text-xs text-muted">{session.minutes}m</span>
          </button>
        );
      })}

      {exams.length === 0 && sessions.length === 0 && <p className="text-faint">Nothing planned.</p>}
    </aside>
  );
}

function ExamCard({ project }: { project: Project }) {
  if (!project.exam) return null;
  const { professor, place, format, allowed } = project.exam;
  return (
    <div className="overflow-hidden rounded-lg" style={{ background: tint(project.color, 22) }}>
      <div className="flex items-center gap-2 px-3 py-2.5 font-semibold text-bg" style={{ background: project.color }}>
        <GraduationCap className="size-4" />
        {project.name} exam
      </div>
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1.5 p-3 text-xs">
        <dt className="text-muted">Professor</dt>
        <dd>{professor}</dd>
        <dt className="text-muted">Place</dt>
        <dd>{place}</dd>
        <dt className="text-muted">Format</dt>
        <dd>{format}</dd>
        <dt className="text-muted">Allowed</dt>
        <dd>{allowed}</dd>
      </dl>
    </div>
  );
}
