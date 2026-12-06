import { useEffect, useState } from "react";
import { AgentList } from "./components/AgentList";
import { Composer } from "./components/Composer";
import { Logo } from "./components/Logo";
import { appVersion } from "./lib/commands";

export function App() {
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    appVersion().then(setVersion, () => setVersion(null));
  }, []);

  return (
    <div className="flex min-h-screen flex-col">
      <header className="flex items-center justify-between px-6 py-4">
        <div className="flex items-center gap-2.5">
          <Logo className="size-7" />
          <span className="text-[15px] font-semibold tracking-tight">LearnShell</span>
        </div>
        {version && (
          <span className="rounded-full border border-border px-2.5 py-0.5 text-xs text-muted">
            v{version}
          </span>
        )}
      </header>

      <main className="mx-auto flex w-full max-w-2xl flex-1 flex-col justify-center gap-12 px-6 pb-16">
        <section className="flex flex-col gap-6">
          <div className="flex flex-col gap-2">
            <h1 className="text-3xl font-semibold tracking-tight">What do you want to learn?</h1>
            <p className="text-[15px] leading-relaxed text-muted">
              Name a topic. LearnShell finds out what you already know, plans the path from there,
              and teaches you step by step.
            </p>
          </div>
          <Composer />
        </section>

        <AgentList />
      </main>
    </div>
  );
}
