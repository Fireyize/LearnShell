# Changelog

All notable changes to LearnShell are listed here. The project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

- The chats talk to real agents: Claude Code or Codex on this computer, with their own sign-in. Claude Code's answer appears as it's written. Pick the agent and model under the chat box.
- Chats are saved, the general one and each project's own, on this computer or on your server, and they move along with "Move to server". The server needs this version for it.
- Drop files on a chat, or paste a screenshot with Ctrl+V, and the agent reads them: images, PDFs, Word and PowerPoint files, and text or code. The files stay on this computer; the chat keeps their names.
- Lessons are real: an agent teaches the idea one small step at a time, with formulas, and ends each step with a question it picks itself, multiple choice or open. Pick an answer with the number keys and say why; the agent reads your reasoning and builds on it. Every lesson is saved with its idea, so you can leave and pick it up later. The server needs this version for it.
- Each project's idea graph is stored for real: its ideas, which idea builds on which, and how well each is held. It moves along with "Move to server". The sample projects keep their sample graph as a start. The server needs this version for it; an older one keeps showing the sample graph.
- A lesson's teacher knows how you answered and reasoned in the lessons on the ideas it builds on, and starts from there.
- Start a new chat with the pencil button or Ctrl+N; the old one stays. The clock button or Ctrl+H lists the earlier chats to go back to. The server needs this version for it.
- Under the chat box: how many tokens each message in this chat sends along, and how much of this week's Claude Code or Codex limit is used.
- Settings shows the connected server's version.
- Each project has a real knowledge base. Drop files anywhere on the project page, or paste a web address or text with Ctrl+V, and they become its sources: PDFs, slides, Word files, images, web pages and notes. A YouTube link brings only the video's title; paste its transcript to add that. Hover a source to remove it. The server needs this version for it.
- The project chat keeps the knowledge base: it can research the web, add sources in its own words, and rewrite, remove or reorder them when you ask. Lessons teach from the knowledge base.
- While the agent answers in a chat, its last steps show under the answer: what it searches on the web, which page or file it reads, which source it writes.
- The chat box grows upward as you write, up to almost half the window, and scrollbars are slim and dark everywhere.
- A flame next to the token count lights up while the chat is cached: the agent's last answer read most of the chat from its cache, and the cache still lasts, so the next message costs far less.
- Click a source to read all of it where the graph is; the back button or the mouse's back button returns to the graph. Deleting a source happens there and asks first.
- The project chat builds the idea graph from the knowledge base and keeps it up to date: the lectures set the order, ideas link across lectures where one needs another, and each idea remembers the sources it was built from. Hand it more sources later and it works them in. A practice exam is the strongest hint: the chat attaches each exam question to the ideas it tests, with its format, and adds ideas the graph lacks. The server needs this version for it.
- Lessons teach from the sources their idea was built from, and practise for that idea's exam questions in the exam's format: multiple choice if the exam is, open questions if not.
- Hover an idea to see the sources it was built from; click one to open it with the idea marked.
- Lessons show what the chats show: the agent and model picker, the token count, this week's usage and the cache flame. Start a new lesson on the same idea with the pencil button or Ctrl+N; the old one stays, and the clock button or Ctrl+H lists the earlier lessons to go back to. The teacher still sees your answers from every lesson on the ideas it builds on. The server needs this version for it.
- Enter sends in the chats and lessons; Shift+Enter starts a new line.
- Opening a source on the project page no longer fades the screen.
- The project page's header sits on a faint card in the project's colour, so it reads apart from the graph or source below.
- Attached images show as small pictures in the chats, both while they wait above the text box and on the sent message. Other files keep their name.
- Click an attached image in a chat to see it large on black, fitted to the window. Click anywhere or press Escape to close it.
- Dictation in the chats and lessons: click the microphone under the box, or press Ctrl+M, to start, and again to stop. While you talk, the speech is written down on this computer about every minute, at a pause, and goes into the box at the cursor; stopping only waits for the last piece. Nothing is sent by itself. It uses the Parakeet speech model on the processor only, at low priority: the copy the Handy app already downloaded, or a one-time download of about 730 MB. The old "Hold Alt to dictate" hint in lessons is gone.
- Clicking an idea opens its page instead of starting a lesson: its state, its inner map, the sources it was built from and its earlier lessons to reopen. Only Start lesson, or Enter, calls the agent. Escape, the mouse's back button or "Back to the graph" return to the graph. Sessions in the plan and ideas in Ctrl+K open the same page; a session named after no idea opens its project.
- Each idea has an inner map: the small steps it's made of, from what you already know up to the idea. The first lesson on an idea builds the map from the idea's sources before it teaches, then asks a question or two to find out what you already know, and every lesson after keeps it up to date: each step is solid, fading or new, judged from your answers. The lesson can change only the map, never the sources. The project chat changes a map when you ask. The server needs this version for it.
- In a lesson, press N or click Map to slide the idea's inner map in from the side, with the step being taught marked. It starts hidden in every lesson.
- Lessons work towards a stated goal. Each lesson opens with what you'll be able to do at the end, tied to the exam when there is one, and the plan to get there; the inner map's last step is that goal. Every message after says which step you're on and how many are left. When the idea's sources are missing or too thin, the teacher says so and suggests what to add through the project chat. The teacher keeps to the idea: things that belong to other ideas get a one-line pointer instead of a detour. A new lesson on an idea knows your answers from the earlier lessons on it and picks up where you left off.
- Codex's short notes on what it's about to do ("I'll check Lecture 2 first") still show while it works, but its saved answer is only what it wrote after its last step, as with Claude Code, so a lesson's goal or step line no longer appears twice. An inner map or idea graph that Codex writes through Windows PowerShell is now read correctly instead of failing with "isn't valid".
- `THIRD_PARTY_NOTICES.md` credits elkjs, which lays out the graphs, and ships with the app.
- While dictation downloads the speech model the first time, a quiet line above the box says so: "Downloading the speech model (730 MB, once)…".
- `THIRD_PARTY_NOTICES.md` also credits the speech engine, transcribe.cpp, with the ggml, miniz and Silero VAD code it builds in, and names the Parakeet model's licence; the model itself doesn't ship with the app.
- When the server is too old to give the project chat its knowledge base or idea graph, or a lesson its idea's material, the answer says so and asks to update the server, instead of the agent quietly working without it.
- Agents can show what they explain, right in the chats and lessons: diagrams drawn in the app's black look, and small live pictures to play with, like a slider that runs a value through a formula or a point to drag. A diagram or picture that's still arriving shows as a quiet grey block until it's complete. The live pictures run sealed off: they can't reach the internet, the computer's files or the app. Lessons use them when they make a step clearer.
- Tables in answers and sources drop the grid: thin lines between rows and a quieter header.
- `THIRD_PARTY_NOTICES.md` credits Mermaid, which draws the diagrams, and the libraries it brings along.
- The idea graph's lines are calmer and clearer: thin curves with a small arrow pointing at the idea that builds on it. A line never runs behind another idea or its label, and lines meeting one idea sit side by side instead of overlapping. Hovering an idea lights up its lines and the ideas they connect, and dims the rest.
- Press Escape to leave an open source and go back to the graph.
- The agents learn rules from you. Tell one what you didn't like, or ask it to remember something, and it proposes a short rule under its answer; Save or Ctrl+S keeps it, Dismiss or Ctrl+D drops it, and nothing is kept without your yes. A rule holds for every agent or for one: the general chat, the project chats or the teacher. Settings lists the rules by agent, where you can change, delete or add them by hand. They move along with "Move to server"; the server needs this version for them, and until then the agents answer without them and say so.

## [0.1.0] - 2026-12-06

- The first release: a clickable prototype of the desktop app for Windows, with the plan, the chat, projects with their idea graph, lessons and Settings. Ideas, sources, sessions and chats are still sample data.
- Categories and projects with their exams are stored for real, on this computer or on your own LearnShell server.
- Connect a server with its address and a pairing code from its log. A connected app can show the code for the next device under Settings > Server > Add a device.
- Settings > About checks for updates and installs a new version in one click. Every update is signature-checked before it installs.
