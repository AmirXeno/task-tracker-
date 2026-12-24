<script lang="ts">
  import { archiveCards, historicalHabit } from "./planning";
  import { planGroups } from "./model.svelte";
  import Unfinished from "./Unfinished.svelte";
  import Planner from "./Planner.svelte";
  import DayActions from "./DayActions.svelte";
  import Updates from "./Updates.svelte";
  import Startup from "./Startup.svelte";
  import TimeEntry from "./TimeEntry.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";
  import {
    Inbox,
    CalendarDays,
    Columns3,
    ListChecks,
    Settings2,
    PanelTop,
    ChartNoAxesCombined,
    Repeat,
    BookOpen,
    Timer,
    Plus,
    ChevronLeft,
    ChevronRight,
    Check,
    Pause,
    Play,
    Square,
    X,
    GripVertical,
    Search,
    Maximize2,
    Target,
    ArrowRight,
    Monitor,
    Clock3,
    Archive,
    LayoutGrid,
  } from "lucide-svelte";
  import {
    init,
    model,
    win,
    put,
    send,
    read,
    list,
    uid,
    shift,
    local,
    tracking,
    clock,
    elapsed,
    duration,
    layouts,
    palettes,
    baseBoard,
    widget,
    file,
    type Row,
    type Task,
  } from "./model.svelte";
  import { boardOrder } from "./report";
  import Insights from "./Insights.svelte";
  import Editor from "./Editor.svelte";
  const nav = [
    ["Today", CalendarDays],
    ["Unfinished Tasks", Clock3],
    ["Inbox", Inbox],
    ["Board", Columns3],
    ["All tasks", ListChecks],
    ["Calendar", BookOpen],
    ["Planning", Target],
    ["Routines", Repeat],
    ["Timers", Timer],
    ["Review", Check],
    ["Analytics", ChartNoAxesCombined],
    ["Archive", Archive],
    ["Settings", Settings2],
  ] as const;
  let time = $state(Date.now()),
    page = $state("Today"),
    modal = $state(""),
    input = $state(""),
    query = $state(""),
    chosen = $state(""),
    selectedBoard = $state("main"),
    space = $state("home"),
    draft = $state<Row>({}),
    was = $state(""),
    source = $state(""),
    message = $state(""),
    dialog: HTMLDialogElement,
    windowKey = widget ? "widget" : "main";
  let prefs = $derived(read("prefs:general")),
    today = $derived(tracking(time, prefs.boundary ?? 4)),
    boardList = $derived([baseBoard, ...list("board")]),
    board = $derived(
      boardList.find((x) => x.id === selectedBoard) ?? baseBoard,
    );
  let spaces = $derived([
      { id: "home", title: "My workspace" },
      ...list("workspace"),
    ]),
    workspace = $derived(read("workspace:" + space)),
    settings = $derived(read("layout:" + windowKey + ":" + space)),
    layout = $derived(
      widget
        ? "Focus"
        : settings.layout || read("layout:default").layout || "Fusion",
    );
  const defaults: Row = {
    Fusion: "Orbit",
    Daybook: "Daybook",
    Planner: "Planner",
    Focus: "Focus",
    Orbit: "Orbit",
    Carbon: "Carbon",
    Board: "Board",
  };
  let appearance = $derived(
      read("layout:" + windowKey + ":" + space + ":" + layout),
    ),
    theme = $derived(appearance.palette || defaults[layout]),
    mode = $derived(appearance.mode || "dark");
  let allTasks = $derived(list("t")),
    trash = $derived(
      ["t", ...planGroups]
        .flatMap((group) =>
          (group === "t" ? allTasks : list(group, true))
            .filter((t) => t.removed)
            .map((t) => ({
              ...t,
              group,
              deletedAt: t.deletedAt ?? t.updated,
              occurrence: t.occurrence,
            })),
        )
        .sort((a, b) => b.deletedAt - a.deletedAt),
    ),
    tasks = $derived(
      allTasks
        .filter((t) => !t.removed)
        .filter((t) => !t.suppressed)
        .sort(boardOrder),
    ),
    plans = $derived(
      list("a").filter(
        (x) => !x.removed && !x.suppressed && !read("t:" + x.task).removed,
      ),
    ),
    timers = $derived(list("timer").filter((x) => x.status !== "finished")),
    projects = $derived(list("project")),
    currentTasks = $derived(tasks.filter((t) => !historicalHabit(t, today))),
    inbox = $derived(
      currentTasks.filter((x) => x.inbox && !x.done && !x.archived),
    );
  let filter = $derived(
      projects.find((p) => p.id === (settings.project ?? workspace.project))
        ?.id ?? "",
    ),
    historyItems = $derived(
      tasks.filter(
        (t) =>
          !t.archived &&
          (!filter || t.project === filter) &&
          (!settings.category || t.category === settings.category) &&
          (!query || t.title.toLowerCase().includes(query.toLowerCase())),
      ),
    );
  let items = $derived(historyItems.filter((t) => !historicalHabit(t, today)));
  let scheduled = $derived(
      new Set(plans.filter((x) => x.day === today).map((x) => x.task)),
    ),
    earlier = $derived(
      new Set(plans.filter((x) => x.day < today).map((x) => x.task)),
    );
  let carry = $derived(
    items.filter(
      (t) =>
        !t.done &&
        !t.habit &&
        earlier.has(t.id) &&
        !plans.some((a) => a.task === t.id && a.day >= today),
    ),
  );
  let daily = $derived(
    items.filter(
      (t) =>
        scheduled.has(t.id) ||
        t.doneDay === today ||
        (!t.done &&
          (t.pinned ||
            (t.due && t.due <= today) ||
            timers.some((x) => x.task === t.id))),
    ),
  );
  let shown = $derived(
    page === "Completed"
      ? historyItems.filter((t) => t.done).sort((a, b) => b.done - a.done)
      : page === "Inbox"
        ? items.filter((t) => t.inbox && !t.done)
        : page === "Today"
          ? daily
          : page === "Archive"
            ? archiveCards(tasks, today)
            : page === "Timers"
              ? historyItems.filter((t) => timers.some((x) => x.task === t.id))
              : page === "Board"
                ? items.filter((t) => !t.inbox && t.board === board.id)
                : items,
  );
  let selected = $derived(
      shown.find((x) => x.id === chosen) ??
        shown.find((x) => !x.done) ??
        shown[0],
    ),
    running = $derived(timers.find((t) => t.status === "running") ?? timers[0]);
  let capturing = $state(false),
    welcome = $state(false),
    collapsed = $state(false),
    search = $state(""),
    dragging = $state(""),
    pending = $state(false);
  let dayLabel = $derived(
    new Date(today + "T12:00:00").toLocaleDateString("en-GB", {
      weekday: "long",
      day: "numeric",
      month: "long",
    }),
  );
  const title = (k: string, id: string) => read(k + ":" + id).title || "";
  const schedule = (t: Task, day: string) =>
    send({ type: "plan", id: t.id, day, minutes: Number(t.estimate || 0) });
  const update = (t: Task, changes: Row) =>
    put("t:" + t.id, { ...t, ...changes });
  function selectPage(name: string) {
    page = name;
    query = "";
    chosen = "";
    if (widget) void put("layout:widget:home", { ...settings, view: name });
  }
  async function appearanceChange(k: string, v: any) {
    await put("layout:" + windowKey + ":" + space + ":" + layout, {
      ...appearance,
      [k]: v,
    });
  }
  async function setting(k: string, v: any) {
    await put("layout:" + windowKey + ":" + space, { ...settings, [k]: v });
  }
  async function first(l: string) {
    if (await put("layout:default", { layout: l })) {
      welcome = false;
      selectPage("Today");
    }
  }
  let dueDays = $state<string[]>([]),
    reviewDay = $state(""),
    minute = $derived(Math.floor(time / 60000));
  $effect(() => {
    if (!model.ready) return;
    void minute;
    void model.rev;
    let active = true;
    invoke<string[]>("pending_reviews")
      .then((days) => {
        if (active) dueDays = days;
      })
      .catch((err) => {
        if (active) model.error = String(err);
      });
    return () => {
      active = false;
    };
  });
  function openReview(date = "") {
    reviewDay = date;
    selectPage("Review");
  }
  onMount(() => {
    if (!widget) void listen("open-board", () => selectPage("Board"));
    if (!widget) void listen("open-review", () => openReview(dueDays[0]));
    void init().then(() => {
      welcome = !widget && !read("layout:default").layout;
      if (widget) page = settings.view || "Today";
      else space = read("prefs:device").space || "home";
    });
    const interval = setInterval(() => (time = Date.now()), 1000);
    return () => clearInterval(interval);
  });
  async function show(name: string) {
    modal = name;
    await tick();
    if (dialog && !dialog.open) dialog.showModal();
    dialog?.querySelector<HTMLInputElement>("input")?.focus();
  }
  let deleting = $state(false);
  async function deleteItem() {
    const key = source + ":" + draft.id;
    if (JSON.stringify(read(key)) !== was) {
      model.error = "Item changed. Reopen it before deleting.";
      return;
    }
    if (
      await send(
        source === "t"
          ? { type: "deleteTask", id: draft.id }
          : { type: "planTrash", key, restore: false },
      )
    ) {
      close();
      chosen = "";
      message = "Moved to Trash · Restore from Archive";
    }
  }
  async function confirmPlanDelete(group: string, item: Row) {
    deleting = true;
    await edit(group, item);
  }
  function close() {
    deleting = false;
    dialog?.close();
    modal = "";
    search = "";
  }
  async function edit(k: string, t?: Row) {
    source = k;
    draft = t
      ? structuredClone($state.snapshot(t))
      : {
          id: uid(),
          title: "",
          board: selectedBoard,
          column: board.columns[1],
          priority: "Normal",
          start: today,
          policy: "habit",
          repeat: "daily",
          every: 1,
          minutes: 25,
          state: "active",
          columns: ["Backlog", "Ready", "In progress", "Waiting", "Done"],
          checklist: [],
        };
    if (k === "off" && t && !draft.title) draft.title = t.label || "Time off";
    was = JSON.stringify(read(k + ":" + draft.id));
    await show("editor");
  }
  async function save(v: Row) {
    const k = source + ":" + v.id;
    if (JSON.stringify(read(k)) !== was) {
      model.error =
        "Changed in another window. Keep this draft or reopen the latest version.";
      return;
    }
    if (await put(k, v)) {
      close();
      if (source === "board") {
        selectedBoard = v.id;
        page = "Board";
      }
      if (source === "workspace") {
        space = v.id;
        await put("prefs:device", { ...read("prefs:device"), space });
      }
    }
  }
  async function add() {
    if (!input.trim() || pending) return;
    pending = true;
    const value = input.trim();
    if (
      await put("t:" + uid(), {
        title: value,
        inbox: true,
        board: "main",
        column: "Backlog",
        created: Date.now(),
        priority: "Normal",
      })
    ) {
      input = "";
      message = "Saved in Inbox";
      setTimeout(() => (message = ""), 2300);
      if (!widget && page !== "Inbox") capturing = false;
    }
    pending = false;
  }
  async function capture() {
    capturing = true;
    await tick();
    captureFocus();
  }
  function captureFocus() {
    captureEl?.focus();
  }
  let captureEl: HTMLInputElement;
  async function start(t: Task, parallel = false) {
    const prev = read("timer:" + t.id),
      m = t.mode || prefs.mode || "stopwatch";
    if (prev.status === "running")
      await send({ type: "control", id: t.id, op: "pause" });
    else if (["ready", "break", "expired"].includes(prev.status))
      await send({
        type: "control",
        id: t.id,
        op: prev.status === "expired" ? "extend" : "focus",
      });
    else
      await send({
        type: "timer",
        id: t.id,
        mode: m,
        minutes: Number(
          m === "pomodoro"
            ? prefs.focus || 25
            : t.minutes || prefs.minutes || 30,
        ),
        parallel,
      });
  }
  function move(t: Task, col: string) {
    if (col === board.columns.at(-1)) {
      if (!t.done) void send({ type: "finish", id: t.id });
      return;
    }
    if (t.done) {
      model.error = "Reopen this task before moving it.";
      return;
    }
    void update(t, { column: col, inbox: false });
  }
  let displays = $state<string[]>([]);
  async function resetWidget() {
    await win("place:reset");
    await setting("zoom", 100);
    collapsed = false;
  }
  function rank(t: Task, step: number) {
    const col = shown.filter(
      (x) => !x.done && x.board === t.board && x.column === t.column,
    );
    const other = col[col.indexOf(t) + step];
    if (other) void send({ type: "reorder", id: t.id, before: other.id });
  }
  function key(e: KeyboardEvent) {
    if (widget && e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "r") {
      e.preventDefault();
      void resetWidget();
      return;
    }
    if (e.isComposing || e.repeat) return;
    if (modal || welcome) return;
    if (
      e.target instanceof HTMLElement &&
      e.target.matches("input,textarea,select,[contenteditable]")
    ) {
      if (e.key === "Escape") {
        query = "";
        capturing = false;
        e.target.blur();
      }
      return;
    }
    if (e.ctrlKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      void show("commands");
      return;
    }
    if (e.altKey || e.ctrlKey || e.metaKey || prefs.disableKeys) return;
    if (
      selected &&
      ["Today", "Inbox", "Board", "All tasks", "Archive", "Timers"].includes(
        page,
      )
    ) {
      if (["ArrowUp", "ArrowDown"].includes(e.key)) {
        e.preventDefault();
        const index =
          shown.indexOf(selected) + (e.key === "ArrowDown" ? 1 : -1);
        chosen = shown[Math.max(0, Math.min(index, shown.length - 1))].id;
        document
          .querySelector<HTMLElement>(
            '[data-task="' + CSS.escape(chosen) + '"] .taskname',
          )
          ?.focus();
        return;
      }
      if (e.key.toLowerCase() === "e") {
        void edit("t", selected);
        return;
      }
      if (e.key === "Delete") {
        e.preventDefault();
        const id = (e.target as HTMLElement)?.closest?.<HTMLElement>(
          "[data-task]",
        )?.dataset.task;
        deleting = true;
        void edit("t", shown.find((t) => t.id === id) ?? selected);
        return;
      }
      if (e.key.toLowerCase() === "x") {
        void send({ type: "finish", id: selected.id });
        return;
      }
    }
    if (e.key.toLowerCase() === (prefs.captureKey || "n")) {
      e.preventDefault();
      void capture();
    }
    if (e.key === "/" && !widget) {
      e.preventDefault();
      document.getElementById("search")?.focus();
    }
    if (selected && e.key.toLowerCase() === (prefs.todayKey || "t"))
      void schedule(selected, today);
    if (
      e.key === " " &&
      selected &&
      !selected.done &&
      !(e.target instanceof HTMLButtonElement)
    ) {
      e.preventDefault();
      void start(selected);
    }
  }
  async function fileAction(kind: string) {
    message = await file(kind);
  }
  import Sync from "./Sync.svelte";
</script>

<svelte:window onkeydown={key} />
{#snippet addBox()}
  <form
    class="inline entry"
    onsubmit={(e) => {
      e.preventDefault();
      void add();
    }}
  >
    <Plus size={16} /><input
      bind:this={captureEl}
      bind:value={input}
      disabled={pending}
      placeholder="Add to Inbox"
      aria-label="Task title"
      dir="auto"
      onkeydown={(e) => {
        if (e.key === "Enter" && e.isComposing) e.preventDefault();
      }}
    /><button class="primary" disabled={pending || !input.trim()}>Add</button>
  </form>
{/snippet}
{#snippet controls(t: Task)}
  {@const timer = read("timer:" + t.id)}
  {#if !t.done && !t.archived}
    <button
      title={timer.status === "running"
        ? "Pause timer"
        : "Start or resume timer"}
      aria-label={"Timer " + t.title}
      onclick={() => start(t)}
    >
      {#if timer.status === "running"}<Pause size={15} />{:else}<Play
          size={15}
        />{/if}
    </button>
  {/if}
{/snippet}
{#snippet task(t: Task, card = false)}
  {@const x = read("timer:" + t.id)}
  <article
    class:card
    class:done={!!t.done}
    class:chosen={selected?.id === t.id &&
      !card &&
      !widget &&
      ["Carbon", "Fusion"].includes(layout)}
    draggable={card}
    ondragstart={(e) => {
      dragging = t.id;
      e.dataTransfer?.setData("text/plain", t.id);
    }}
    ondragend={() => (dragging = "")}
    data-task={t.id}
  >
    <button
      class="check"
      aria-label={(t.done ? "Reopen " : "Complete ") + t.title}
      onclick={() => send({ type: "finish", id: t.id })}
    >
      {#if t.done}<Check size={14} />{/if}
    </button>
    <button
      class="taskname"
      onclick={() => {
        chosen = t.id;
        if (
          !["Fusion", "Carbon"].includes(layout) ||
          page === "Board" ||
          card ||
          widget
        )
          void edit("t", t);
      }}
      ondblclick={() => edit("t", t)}
    >
      <strong dir="auto">{t.title}</strong><small>
        {title("project", t.project) ||
          title("category", t.category) ||
          (t.habit ? "Routine" : t.inbox ? "Inbox" : t.column)}
        {t.due ? " · Due " + t.due : ""}
        {t.priority === "High" ? " · High" : ""}
      </small>
    </button>
    {#if card && !t.done}<button title="Move up" onclick={() => rank(t, -1)}>
        ↑
      </button><button title="Move down" onclick={() => rank(t, 1)}>
        ↓
      </button>{/if}
    {#if t.estimate && !widget}<small>{duration(t.estimate)}</small>{/if}
    {#if x.status && x.status !== "finished"}<span class="time">
        {clock(x.status === "break" ? x.until - time : elapsed(x, time))}
      </span>{/if}
    {#if !t.done && !scheduled.has(t.id) && !t.archived}<button
        title="Schedule today"
        aria-label={"Schedule " + t.title}
        onclick={() => schedule(t, today)}
      >
        <CalendarDays size={15} />
      </button>{/if}
    {@render controls(t)}
    <button
      aria-label={"Edit " + t.title}
      title="Edit task"
      onclick={() => edit("t", t)}
    >
      •••
    </button>
  </article>
{/snippet}
{#snippet session(x: Task)}
  {@const t = tasks.find((t) => t.id === x.task)}
  {#if t}
    <div class="session">
      <div class="inline">
        <div class="grow">
          <small>{x.mode} · {x.status}</small><strong dir="auto">
            {t.title}
          </strong>
        </div>
        <b class="time">
          {clock(
            x.status === "break"
              ? x.until - time
              : x.status === "running" && x.until
                ? x.until - time
                : elapsed(x, time),
          )}
        </b>
      </div>
      <div class="inline">
        {#if !t.done}<button onclick={() => start(t)}>
            {x.status === "running"
              ? "Pause"
              : x.status === "expired"
                ? "+10 min"
                : x.status === "break" || x.status === "ready"
                  ? "Start focus"
                  : "Resume"}
          </button>{/if}
        <button
          onclick={() => send({ type: "control", id: t.id, op: "finish" })}
        >
          <Square size={12} />End session
        </button>
        {#if x.status === "recovery"}<small>
            Interrupted time excluded
          </small>{/if}
      </div>
    </div>
  {/if}
{/snippet}
<div
  class="app"
  class:widget
  class:compact={appearance.density === "Compact"}
  class:light={mode === "light"}
  data-theme={theme}
  data-layout={layout}
  style:--radius={(appearance.radius ?? (layout === "Carbon" ? 5 : 15)) + "px"}
  style:zoom={widget ? (settings.zoom || 100) / 100 : 1}
  style:opacity={widget ? (settings.opacity || 100) / 100 : 1}
>
  {#if !model.ready}<div class="center">
      {model.error || "Opening local workspace…"}
    </div>
  {:else if welcome}
    <div class="welcome">
      <div class="brand"><i></i>QuestHUD</div>
      <h1>Choose your starting layout</h1>
      <p>
        Change layouts and colors independently at any time. No account needed.
      </p>
      <div class="choices">
        {#each layouts as l}<button
            data-theme={defaults[l]}
            onclick={() => first(l)}
          >
            <div class="mini" data-mini={l}>
              {#each Array(6) as _}<span></span>{/each}
            </div>
            <strong>{l}</strong><small>
              {(
                {
                  Fusion: "Task list + rounded inspector",
                  Carbon: "Compact task inspector",
                  Orbit: "Project cards",
                  Daybook: "Daily agenda",
                  Focus: "Simple checklist",
                  Board: "Kanban workflow",
                  Planner: "Tasks and progress",
                } as Row
              )[l]}
            </small>
          </button>{/each}
      </div>
    </div>
  {:else if widget}
    <div class="widgetbar inline">
      <span class="grow" data-tauri-drag-region>
        <GripVertical size={14} /> QuestHUD
      </span>{#if dueDays.length}<button
          title="Pending reviews"
          onclick={() => win("review")}
        >
          Review · {dueDays.length}
        </button>{/if}<button
        title="Collapse"
        onclick={() => (collapsed = !collapsed)}
      >
        {collapsed ? "＋" : "−"}
      </button><button title="Main window" onclick={() => win("main")}>
        <Maximize2 size={14} />
      </button><button title="Hide widget" onclick={() => win("hide")}>
        <X size={15} />
      </button>
    </div>
    {#if running}{@render session(running)}{/if}
    {#if !collapsed}<div class="widget-filters">
        <select
          aria-label="Widget view"
          value={page}
          onchange={(e) => selectPage(e.currentTarget.value)}
        >
          {#each ["Today", "Inbox", "All tasks", "Timers", "Completed", "Sessions"] as v}<option>
              {v}
            </option>{/each}
        </select>
        <select
          aria-label="Widget project"
          value={filter}
          onchange={(e) => setting("project", e.currentTarget.value)}
        >
          <option value="">All projects</option>{#each projects as p}<option
              value={p.id}
            >
              {p.title}
            </option>{/each}
        </select>
        <select
          aria-label="Widget category"
          value={settings.category || ""}
          onchange={(e) => setting("category", e.currentTarget.value)}
        >
          <option value="">
            All categories
          </option>{#each list("category").filter((x) => !x.archived) as c}<option
              value={c.id}
            >
              {c.title}
            </option>{/each}
        </select>
        <button
          title="Appearance"
          onclick={() => {
            show("style");
            void invoke<string[]>("monitors")
              .then((x) => (displays = x))
              .catch(() => {});
          }}
        >
          <Settings2 size={16} /> Appearance
        </button>
      </div>
      <div class="scroll">
        {#if page === "Sessions"}
          {#each list("s")
            .filter((s) => !s.removed && historyItems.some((t) => t.id === s.task))
            .sort((a, b) => (b.ended || b.createdAt || b.started || Date.parse(b.day) || 0) - (a.ended || a.createdAt || a.started || Date.parse(a.day) || 0)) as s (s.id)}{@const sessionDay =
              s.day ||
              tracking(
                s.ended || s.createdAt || s.started || Date.now(),
                prefs.boundary ?? 4,
              )}<small>{sessionDay}</small><TimeEntry
              entry={s}
              day={sessionDay}
            />{:else}<p>No sessions yet.</p>{/each}
        {:else}
          {#each shown as t (t.id)}{@render task(t)}{:else}<p>
              Nothing here yet.
            </p>{/each}{/if}
      </div>
      {@render addBox()}{/if}
  {:else}
    <aside>
      <div class="brand"><i></i>QuestHUD</div>
      <select
        aria-label="Workspace"
        value={space}
        onchange={(e) => {
          space = e.currentTarget.value;
          void put("prefs:device", { ...read("prefs:device"), space });
        }}
      >
        {#each spaces as sp}<option value={sp.id}>{sp.title}</option>{/each}
      </select>
      {#each nav as pair}{@const Icon = pair[1]}<button
          title={pair[0]}
          class:active={page === pair[0]}
          onclick={() => selectPage(pair[0])}
        >
          <Icon size={17} /><span>
            {pair[0]}
          </span>{#if pair[0] === "Inbox"}<small>
              {inbox.length}
            </small>{:else if pair[0] === "Review" && dueDays.length}<small>
              {dueDays.length}
            </small>{/if}
        </button>{/each}
      <div class="grow"></div>
      <button title="Show widget" onclick={() => win("widget")}>
        <PanelTop size={16} /><span>Show widget</span>
      </button>
      <small>Local · {layout}</small>
    </aside>
    <section class="main">
      <header class="inline">
        <button title="Commands · Ctrl K" onclick={() => show("commands")}>
          <Search size={16} />
        </button><input
          id="search"
          class="grow"
          aria-label="Filter tasks"
          placeholder="Filter tasks   /"
          bind:value={query}
        />
        <button title="Customize workspace" onclick={() => show("style")}>
          <LayoutGrid size={16} />{layout}
        </button><button class="primary" onclick={capture}>
          <Plus size={16} />Add task
        </button>
      </header>
      <div class="scroll body">
        <div class="inline heading">
          <div class="grow">
            <small>{dayLabel}</small>
            <h1>{page}</h1>
          </div>
          {#if ["Today", "Board", "All tasks", "Analytics"].includes(page)}<select
              aria-label="Project filter"
              value={filter}
              onchange={(e) => setting("project", e.currentTarget.value)}
            >
              <option value="">All projects</option>{#each projects as p}<option
                  value={p.id}
                >
                  {p.title}
                </option>{/each}
            </select>{/if}
        </div>
        {#if capturing || page === "Inbox"}{@render addBox()}{/if}
        {#if page === "Today"}
          {#if dueDays.length}<button
              class="notice"
              onclick={() => openReview(dueDays[0])}
            >
              Catch up · {dueDays.length} pending {dueDays.length === 1
                ? "review"
                : "reviews"} →
            </button>{/if}
          {#if read("review:" + shift(today, -1)).nextDayNote}<p
              class="notice"
              dir="auto"
            >
              {read("review:" + shift(today, -1)).nextDayNote}
              <button onclick={() => openReview(shift(today, -1))}>
                Edit reminder
              </button>
            </p>{/if}
          {@const capacity =
            prefs.availability?.[new Date(today + "T12:00:00").getDay()]}
          {@const booked = plans
            .filter((a) => a.day === today)
            .reduce((n, a) => n + Number(a.minutes || 0), 0)}
          {#if list("off").some((o) => !o.removed && o.start <= today && o.end >= today)}<small>
              Day off
            </small>
          {:else if capacity != null}<small>
              Booked {duration(booked)} of {duration(capacity * 60)}{booked >
              capacity * 60
                ? " · Over capacity"
                : ""}
            </small>{/if}
          {#if carry.length}<details>
              <summary>
                Carryover · {carry.length}
              </summary>{#each carry as t (t.id)}{@render task(t)}{/each}
            </details>{/if}
        {/if}
        {#if page === "Unfinished Tasks"}
          <Unfinished {today} bind:query {edit} />
        {:else if page === "Board" || (layout === "Board" && page === "Today")}
          <div class="inline wrap">
            <select aria-label="Board" bind:value={selectedBoard}>
              {#each boardList as b}<option value={b.id}>
                  {b.title}
                </option>{/each}
            </select><button onclick={() => edit("board")}>
              + Board
            </button>{#if selectedBoard !== "main"}<button
                onclick={() => edit("board", board)}
              >
                Columns
              </button>{/if}<button onclick={() => edit("t")}>+ Card</button>
          </div>
          <div class="lanes">
            {#each board.columns as col, i}<div
                class="lane"
                role="group"
                aria-label={col}
                ondragover={(e) => e.preventDefault()}
                ondrop={(e) => {
                  e.preventDefault();
                  const t = shown.find((t) => t.id === dragging);
                  if (t) move(t, col);
                  dragging = "";
                }}
              >
                <h3>{col}</h3>
                {#each shown.filter((t) => t.board === board.id && (t.done ? i === board.columns.length - 1 : t.column === col)) as t (t.id)}{@render task(
                    t,
                    true,
                  )}{/each}
              </div>{/each}
          </div>
        {:else if page === "Timers"}
          {#each timers as x (x.id)}{@render session(x)}{:else}<p>
              Start a timer from a task.
            </p>{/each}
        {:else if ["Today", "All tasks", "Inbox", "Archive"].includes(page)}
          {#if page === "Archive"}
            <details>
              <summary>Trash · {trash.length}</summary>
              <p>Items are permanently removed from Trash after 30 days.</p>
              {#each trash as t (t.group + ":" + t.id)}
                <article>
                  <span class="grow" dir="auto">{t.title}</span><small>
                    {t.group === "t" ? "Task" : t.group}
                    {t.occurrence || ""} · Expires {new Date(
                      t.deletedAt + 30 * 86400000,
                    ).toLocaleDateString()}
                  </small>
                  <button
                    disabled={model.busy}
                    onclick={() =>
                      send(
                        t.group === "t"
                          ? { type: "restoreTask", id: t.id }
                          : {
                              type: "planTrash",
                              key: t.group + ":" + t.id,
                              restore: true,
                            },
                      )}
                  >
                    Restore
                  </button>
                </article>
              {:else}<p>Trash is empty.</p>{/each}
            </details>
          {/if}
          {#if layout === "Orbit"}
            {#if running}{@render session(running)}{/if}
            <div class="lanes">
              {#each [...new Set(shown.map( (t) => (title("project", t.project) ? t.project : "") ))] as id}<div
                  class="lane"
                >
                  <h3>{title("project", id) || "Standalone"}</h3>
                  {#each shown.filter((t) => (title("project", t.project) ? t.project : "") === id) as t (t.id)}{@render task(
                      t,
                      true,
                    )}{/each}
                </div>{:else}<p>
                  No matching tasks. Schedule from Inbox or All tasks.
                </p>{/each}
            </div>
          {:else}
            <div
              class="split"
              style:--ratio={(appearance.ratio ?? 1.6) + "fr"}
              class:reverse={appearance.reverse}
              class:single={layout === "Focus" || appearance.hide}
            >
              <div class="items">
                {#if layout === "Focus" && running}{@render session(
                    running,
                  )}{/if}
                {#each shown as t (t.id)}{#if layout === "Daybook"}<small>
                      {t.reminder?.slice(11) || t.priority || "Flexible"}
                    </small>{/if}{@render task(t)}{:else}<div class="empty">
                    <ListChecks size={30} />
                    <h2>
                      {page === "Inbox" ? "Inbox clear" : "No matching tasks"}
                    </h2>
                    <p>
                      {page === "Today"
                        ? "Schedule from Inbox or All tasks to plan your day."
                        : "Capture a task to get started."}
                    </p>
                    <button onclick={capture}>+ Add to Inbox</button>
                  </div>{/each}
              </div>
              {#if !appearance.hide && layout !== "Focus"}
                <div class="inspector">
                  {#if layout === "Planner" || layout === "Daybook"}
                    {#if layout === "Daybook"}<div class="date">
                        {today.slice(-2)}
                      </div>{/if}
                    <small>Daily progress</small>
                    <h2>
                      {daily.filter((t) => t.done).length} of {daily.length} done
                    </h2>
                    <progress
                      max={daily.length || 1}
                      value={daily.filter((t) => t.done).length}
                    ></progress>
                    {#if running}{@render session(running)}{/if}
                    <h3>Projects</h3>
                    {#each projects as p}<p>
                        {p.title} · {daily.filter(
                          (t) => t.project === p.id && t.done,
                        ).length}/{daily.filter((t) => t.project === p.id)
                          .length}
                      </p>{/each}
                    <button onclick={() => selectPage("Review")}>
                      Daily review <ArrowRight size={14} />
                    </button>
                  {:else if selected}
                    {@const t = selected}{@const x = timers.find(
                      (x) => x.task === t.id,
                    )}
                    <div class="eyebrow">Task details</div>
                    <h2 dir="auto">{t.title}</h2>
                    <small>{title("project", t.project) || "Standalone"}</small>
                    {#if x}{@render session(x)}{:else if !t.done}<div
                        class="session"
                      >
                        <small>{t.mode || prefs.mode || "Stopwatch"}</small><b
                          class="time"
                        >
                          00:00:00
                        </b>
                        <div class="inline wrap">
                          <button onclick={() => start(t)}>
                            Start
                          </button>{#if running}<button
                              onclick={() => start(t, true)}
                            >
                              Run both
                            </button>{/if}
                        </div>
                      </div>{/if}
                    <p dir="auto">{t.notes || ""}</p>
                    {#each t.checklist || [] as check, i}<label class="inline">
                        <input
                          type="checkbox"
                          checked={check.done}
                          onchange={() =>
                            update(t, {
                              checklist: t.checklist.map((c: Row, j: number) =>
                                i === j ? { ...c, done: !c.done } : c,
                              ),
                            })}
                        />{check.text || check.title}
                      </label>{/each}
                    <div class="pair">
                      Estimate <strong>{duration(t.estimate || 0)}</strong>
                    </div>
                    <div class="pair">
                      Deadline <strong>{t.due || "None"}</strong>
                    </div>
                    <div class="inline wrap">
                      <button class="primary" onclick={() => edit("t", t)}>
                        Edit task
                      </button>{#if !t.done}<button
                          onclick={() => schedule(t, today)}
                        >
                          Today
                        </button><button
                          onclick={() => schedule(t, shift(today, 1))}
                        >
                          Tomorrow
                        </button>{/if}
                    </div>
                  {:else}<p>Select a task to see its details.</p>{/if}
                </div>{/if}
            </div>{/if}
        {:else if page === "Planning" || page === "Routines"}
          {#if page === "Planning"}<Planner
              tasks={currentTasks}
              {plans}
              {today}
            />{:else}<DayActions day={today} {today} range />{/if}
          {#each page === "Planning" ? ["period", "goal", "project", "milestone", "category"] : ["routine", "off"] as group}
            <div class="inline headrow">
              <h2 class="grow">
                {group === "off"
                  ? "Days off"
                  : group === "category"
                    ? "Categories"
                    : group[0].toUpperCase() + group.slice(1) + "s"}
              </h2>
              <button onclick={() => edit(group)}>+ New</button>
            </div>
            {#each list(group).filter((x) => !x.removed && !x.archived && x.state !== "archived") as p (p.id)}<article>
                <button class="grow taskname" onclick={() => edit(group, p)}>
                  <strong>{p.title || p.label || p.start}</strong><small>
                    {p.policy ||
                      title("goal", p.goal) ||
                      title("project", p.project)}
                    {p.start || ""}
                    {p.end || ""}
                  </small>
                </button>{#if group !== "off"}<button
                    onclick={() =>
                      put(group + ":" + p.id, {
                        ...p,
                        archived: true,
                        ...(group === "routine" ? { state: "archived" } : {}),
                      })}
                  >
                    Archive
                  </button>{/if}
                {#if planGroups.includes(group)}<button
                    onclick={() => confirmPlanDelete(group, p)}
                  >
                    Delete
                  </button>{/if}
                {#if group === "off"}<button
                    onclick={() => put("off:" + p.id, { ...p, removed: true })}
                  >
                    Remove time off
                  </button>{/if}
                {#if group === "routine"}<button
                    onclick={() =>
                      send({ type: "occurrence", id: p.id, day: today })}
                  >
                    Add today
                  </button><button
                    onclick={() =>
                      put("routine:" + p.id, {
                        ...p,
                        state: p.state === "active" ? "paused" : "active",
                        last: today,
                      })}
                  >
                    {p.state === "active" ? "Pause" : "Resume"}
                  </button>{/if}
              </article>{/each}
            {#if group !== "off" && list(group).some((x) => x.archived || x.state === "archived")}<details>
                <summary>
                  Archived · {group}
                </summary>{#each list(group).filter((x) => x.archived || x.state === "archived") as x}<article>
                    {x.title}<button
                      onclick={() =>
                        put(group + ":" + x.id, {
                          ...x,
                          archived: false,
                          ...(group === "routine"
                            ? { state: "paused", last: today }
                            : {}),
                        })}
                    >
                      Restore{group === "routine" ? " paused" : ""}
                    </button>
                    {#if planGroups.includes(group)}<button
                        onclick={() => confirmPlanDelete(group, x)}
                      >
                        Delete
                      </button>{/if}
                  </article>{/each}
              </details>{/if}
          {/each}
        {:else if page === "Settings"}
          <h2>This computer</h2>
          <Startup />
          <Updates />
          <div class="inline wrap">
            <button onclick={() => edit("prefs", { id: "general", ...prefs })}>
              Timers, reminders & keys
            </button><button onclick={() => edit("workspace")}>
              New workspace
            </button><button onclick={() => show("style")}>
              Appearance
            </button><button onclick={() => win("quit")}>
              Pause timers and quit
            </button>
          </div>
          {@const flagged = list("completion").filter(
            (c) => c.legacy && c.timeReview === "pending",
          )}
          {#if flagged.length}<h2>
              Imported time to review · {flagged.length}
            </h2>
            <p>
              These durations are excluded from totals until you accept or
              correct them.
            </p>
            {#each flagged as c (c.id)}<TimeEntry
                entry={c}
                day={today}
                legacy
              />{/each}
          {/if}
          <h2>Data and recovery</h2>
          <p>
            Backups and exports contain private information. Import and restore
            require a fresh profile. Merge adds missing records and keeps your
            local version of conflicts until you choose below. Disconnect sync
            first. A safety copy is created first.
          </p>
          <div class="inline wrap">
            {#each [["backup", "Create backup"], ["export", "Export history"], ["import", "Import v4 JSON"], ["merge", "Merge v4 JSON"], ["restore", "Restore SQLite"]] as a}<button
                onclick={() => fileAction(a[0])}
              >
                {a[1]}
              </button>{/each}
          </div>
          <p>
            Changes are stored on this PC. No account or network is required.
          </p>
          <Sync />
        {:else}<Insights
            {dueDays}
            {minute}
            bind:reviewDay
            category={page === "Review" ? "" : settings.category || ""}
            {page}
            {today}
            {tasks}
            {plans}
            {timers}
            filter={page === "Review" ? "" : filter}
            {inbox}
            {edit}
          />{/if}
      </div>
      <footer class="inline">
        <span class="grow">
          {daily.filter((t) => t.done).length} of {daily.length} complete today
        </span>{duration(
          plans
            .filter((a) => a.day === today)
            .reduce((n, a) => n + a.minutes, 0),
        )} planned <span>·</span>{model.busy ? "Saving…" : "Saved locally"}
      </footer>
    </section>{/if}
  {#if message || model.error}<button
      class="toast"
      onclick={() => {
        message = "";
        model.error = "";
      }}
    >
      {model.error || message} ×
    </button>{/if}
  <dialog bind:this={dialog} oncancel={close}>
    <div class="inline">
      <h2 class="grow">
        {modal === "style"
          ? "Appearance"
          : modal === "commands"
            ? "Commands"
            : source === "t"
              ? "Task details"
              : source}
      </h2>
      {#if modal === "editor" && (source === "t" || planGroups.includes(source)) && !deleting && read(source + ":" + draft.id).title}
        <button
          class="danger"
          onclick={() => {
            deleting = true;
            dialog.scrollTop = 0;
          }}
        >
          Delete {source === "t" ? "task" : source}
        </button>
      {/if}
      <button aria-label="Close" onclick={close}><X size={18} /></button>
    </div>
    {#if modal === "editor"}
      {#if deleting}
        <h3>Move <bdi>{draft.title}</bdi> to Trash?</h3>
        <p>
          Restore it from Archive → Trash within 30 days. Unsaved edits will be
          discarded.
          {#if source === "routine"}This stops future occurrences. Existing
            tasks, calendar entries and recorded time stay in place. Restoring
            keeps the previous schedule status and skips missed dates.
          {:else if source === "t"}Saved time entries stay in your history.{:else}Linked
            tasks and other planning items stay in place. Restoring this {source}
            reconnects unchanged links.{/if}
        </p>
        {#if source === "t" && (draft.routine || draft.habit)}<p>
            Only this occurrence will be deleted. The schedule will continue.
          </p>{/if}
        {#if source === "t" && timers.some((t) => t.task === draft.id)}<p>
            This will stop the timer and save its recorded time.
          </p>{/if}
        {#if model.error}<p role="alert">{model.error}</p>{/if}
        <div class="inline wrap">
          <button disabled={model.busy} onclick={() => (deleting = false)}>
            Cancel
          </button>
          <button disabled={model.busy} class="danger" onclick={deleteItem}>
            Move to Trash
          </button>
        </div>
      {/if}
      <div hidden={deleting}>
        <Editor
          {deleting}
          {draft}
          {source}
          {save}
          {today}
          {boardList}
          {close}
        />
      </div>
    {:else if modal === "commands"}<input
        placeholder="Find a command"
        bind:value={search}
      />
      <div class="commands">
        {#each ["Add task", ...nav.map((n) => n[0]), "Show widget", "Appearance"].filter( (n) => n
              .toLowerCase()
              .includes(search.toLowerCase()) ) as n}<button
            onclick={() => {
              close();
              if (n === "Add task") void capture();
              else if (n === "Appearance") void show("style");
              else if (n === "Show widget") void win("widget");
              else {
                if (widget) void win("main");
                else selectPage(n);
              }
            }}
          >
            {n}
          </button>{/each}
      </div>
    {:else if modal === "style"}
      {#if !widget}<label>
          Layout<select
            value={layout}
            onchange={(e) => setting("layout", e.currentTarget.value)}
          >
            {#each layouts as l}<option>{l}</option>{/each}
          </select>
        </label>{/if}
      <label>
        Palette<select
          value={theme}
          onchange={(e) => appearanceChange("palette", e.currentTarget.value)}
        >
          {#each palettes as p}<option>{p}</option>{/each}
        </select>
      </label>
      <label>
        Color mode<select
          value={mode}
          onchange={(e) => appearanceChange("mode", e.currentTarget.value)}
        >
          <option value="light">Light</option><option value="dark">Dark</option>
        </select>
      </label>
      <label>
        Density<select
          value={appearance.density || "Comfortable"}
          onchange={(e) => appearanceChange("density", e.currentTarget.value)}
        >
          <option>Comfortable</option><option>Compact</option>
        </select>
      </label>
      <label>
        Corner radius<input
          type="range"
          min="0"
          max="22"
          value={appearance.radius ?? 15}
          onchange={(e) =>
            appearanceChange("radius", Number(e.currentTarget.value))}
        />
      </label>
      {#if widget}
        <label>
          Zoom · {settings.zoom || 100}%<input
            type="range"
            min="75"
            max="150"
            step="5"
            value={settings.zoom || 100}
            onchange={(e) => setting("zoom", Number(e.currentTarget.value))}
          />
        </label>
        <button onclick={resetWidget}>Reset widget · Ctrl+Shift+R</button>
        {#each displays as name, i}<button onclick={() => win("place:" + i)}>
            Move to {name}
          </button>{/each}
        <label>
          Opacity<input
            type="range"
            min="40"
            max="100"
            value={settings.opacity || 100}
            onchange={(e) => setting("opacity", Number(e.currentTarget.value))}
          />
        </label><button
          onclick={() => {
            close();
            void win("through");
          }}
        >
          Click through · unlock from tray
        </button>
      {:else}<label>
          Category filter<select
            value={settings.category || ""}
            onchange={(e) => setting("category", e.currentTarget.value)}
          >
            <option value="">
              All categories
            </option>{#each list("category") as c}<option value={c.id}>
                {c.title}
              </option>{/each}
          </select>
        </label>
        <div class="inline wrap">
          <label>
            Panel balance<input
              type="range"
              min="0.7"
              max="3"
              step="0.1"
              value={appearance.ratio ?? 1.6}
              onchange={(e) =>
                appearanceChange("ratio", Number(e.currentTarget.value))}
            />
          </label><button
            onclick={() =>
              put("layout:" + windowKey + ":" + space + ":" + layout, {})}
          >
            Reset appearance
          </button><button
            onclick={() => appearanceChange("reverse", !appearance.reverse)}
          >
            Swap panels
          </button><button
            onclick={() => appearanceChange("hide", !appearance.hide)}
          >
            {appearance.hide ? "Show" : "Hide"} side panel
          </button><button onclick={() => put("layout:default", { layout })}>
            Set as default
          </button>
        </div>{/if}
    {/if}
    {#if model.error}<p role="alert">{model.error}</p>{/if}
  </dialog>
</div>
