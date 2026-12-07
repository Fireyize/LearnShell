import * as P from "@phosphor-icons/react";
import * as L from "lucide-react";
import { EMOJI, type EmojiName } from "./emoji";
import { useIconStyle } from "./style";

type Entry = { lucide: L.LucideIcon; phosphor: P.Icon; emoji: EmojiName };

/** Every icon the app uses, drawn in each icon set the learner can pick in Settings. */
const ICONS = {
  calendar: { lucide: L.CalendarDays, phosphor: P.CalendarDotsIcon, emoji: "spiral-calendar" },
  chat: { lucide: L.MessageSquare, phosphor: P.ChatCircleIcon, emoji: "speech-balloon" },
  gear: { lucide: L.Settings, phosphor: P.GearIcon, emoji: "gear" },
  cap: { lucide: L.GraduationCap, phosphor: P.GraduationCapIcon, emoji: "graduation-cap" },
  page: { lucide: L.FileText, phosphor: P.FilePdfIcon, emoji: "page-facing-up" },
  slides: { lucide: L.Presentation, phosphor: P.PresentationChartIcon, emoji: "film-projector" },
  transcript: { lucide: L.Subtitles, phosphor: P.SubtitlesIcon, emoji: "studio-microphone" },
  notes: { lucide: L.NotebookPen, phosphor: P.NotePencilIcon, emoji: "memo" },
  image: { lucide: L.Image, phosphor: P.ImageIcon, emoji: "page-facing-up" },
  brain: { lucide: L.Brain, phosphor: P.BrainIcon, emoji: "brain" },
  sigma: { lucide: L.Sigma, phosphor: P.SigmaIcon, emoji: "abacus" },
  chart: { lucide: L.ChartColumn, phosphor: P.ChartBarIcon, emoji: "bar-chart" },
  database: { lucide: L.Database, phosphor: P.DatabaseIcon, emoji: "card-file-box" },
  cpu: { lucide: L.Cpu, phosphor: P.CpuIcon, emoji: "desktop-computer" },
  code: { lucide: L.Code, phosphor: P.CodeIcon, emoji: "crab" },
  function: { lucide: L.SquareFunction, phosphor: P.FunctionIcon, emoji: "chart-increasing" },
  vector: { lucide: L.MoveUpRight, phosphor: P.ArrowUpRightIcon, emoji: "bow-and-arrow" },
  loss: { lucide: L.TrendingDown, phosphor: P.TrendDownIcon, emoji: "chart-decreasing" },
  chain: { lucide: L.Link, phosphor: P.LinkSimpleIcon, emoji: "chains" },
  compass: { lucide: L.Compass, phosphor: P.CompassIcon, emoji: "compass" },
  network: { lucide: L.Network, phosphor: P.GraphIcon, emoji: "spider-web" },
  mountain: { lucide: L.Mountain, phosphor: P.MountainsIcon, emoji: "snow-capped-mountain" },
  gauge: { lucide: L.Gauge, phosphor: P.GaugeIcon, emoji: "level-slider" },
  rocket: { lucide: L.Gauge, phosphor: P.RocketIcon, emoji: "rocket" },
  shuffle: { lucide: L.Shuffle, phosphor: P.ShuffleIcon, emoji: "shuffle-tracks-button" },
  rewind: { lucide: L.Undo2, phosphor: P.ArrowCounterClockwiseIcon, emoji: "counterclockwise-arrows-button" },
  robot: { lucide: L.Brain, phosphor: P.RobotIcon, emoji: "robot" },
  grid: { lucide: L.Grid3x3, phosphor: P.GridNineIcon, emoji: "input-numbers" },
  axes: { lucide: L.Axis3d, phosphor: P.ArrowsOutCardinalIcon, emoji: "triangular-ruler" },
  scale: { lucide: L.Scale, phosphor: P.ScalesIcon, emoji: "balance-scale" },
  sparkle: { lucide: L.Sparkle, phosphor: P.SparkleIcon, emoji: "sparkles" },
  dice: { lucide: L.Dices, phosphor: P.DiceFiveIcon, emoji: "game-die" },
  layers: { lucide: L.Layers, phosphor: P.StackIcon, emoji: "test-tube" },
  percent: { lucide: L.Percent, phosphor: P.PercentIcon, emoji: "hundred-points" },
  target: { lucide: L.Target, phosphor: P.TargetIcon, emoji: "bullseye" },
  table: { lucide: L.Table, phosphor: P.TableIcon, emoji: "card-index" },
  merge: { lucide: L.GitMerge, phosphor: P.GitMergeIcon, emoji: "puzzle-piece" },
  key: { lucide: L.Key, phosphor: P.KeyIcon, emoji: "key" },
  boxes: { lucide: L.Boxes, phosphor: P.CubeIcon, emoji: "package" },
  repeat: { lucide: L.Repeat, phosphor: P.RepeatIcon, emoji: "repeat-button" },
  timer: { lucide: L.Timer, phosphor: P.TimerIcon, emoji: "stopwatch" },
  lock: { lucide: L.Lock, phosphor: P.LockIcon, emoji: "locked" },
  handshake: { lucide: L.Link, phosphor: P.HandshakeIcon, emoji: "handshake" },
  hourglass: { lucide: L.Clock, phosphor: P.HourglassIcon, emoji: "hourglass-not-done" },
  bolt: { lucide: L.Workflow, phosphor: P.LightningIcon, emoji: "high-voltage" },
  format: { lucide: L.ClipboardList, phosphor: P.ExamIcon, emoji: "writing-hand" },
  teacher: { lucide: L.User, phosphor: P.ChalkboardTeacherIcon, emoji: "teacher" },
  pin: { lucide: L.MapPin, phosphor: P.MapPinIcon, emoji: "round-pushpin" },
  allowed: { lucide: L.CircleCheck, phosphor: P.CheckCircleIcon, emoji: "check-mark-button" },
  history: { lucide: L.History, phosphor: P.ClockCounterClockwiseIcon, emoji: "hourglass-not-done" },
  compose: { lucide: L.SquarePen, phosphor: P.NotePencilIcon, emoji: "memo" },
  cache: { lucide: L.Flame, phosphor: P.FireIcon, emoji: "fire" },
  mic: { lucide: L.Mic, phosphor: P.MicrophoneIcon, emoji: "studio-microphone" },
} satisfies Record<string, Entry>;

export type IconName = keyof typeof ICONS;

/** True when `name` is an icon the app can draw, for names that come from stored data. */
export function isIconName(name: string): name is IconName {
  return Object.hasOwn(ICONS, name);
}

interface IconProps {
  name: IconName;
  className?: string;
  /** Tints line icons; emojis keep their own colours. */
  color?: string;
}

export function Icon({ name, className, color }: IconProps) {
  const style = useIconStyle();
  const entry: Entry = ICONS[name];
  if (style === "emoji") {
    return (
      <svg
        viewBox="0 0 32 32"
        aria-hidden
        className={className}
        // The markup comes from the bundled emoji set, never from user input.
        dangerouslySetInnerHTML={{ __html: EMOJI[entry.emoji] }}
      />
    );
  }
  if (style === "phosphor") {
    const Phosphor = entry.phosphor;
    return <Phosphor weight="duotone" aria-hidden className={className} color={color} />;
  }
  const Lucide = entry.lucide;
  return <Lucide aria-hidden className={className} style={color ? { color } : undefined} />;
}
