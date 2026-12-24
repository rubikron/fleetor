import { useState } from "react";
import { MessageFeed } from "./MessageFeed";
import type { PaneId } from "../fleet/types";
import { EventFeed } from "./EventFeed";
import type { MessageEvent, CommandEvent, FleetEvent } from "../fleet/types";
import type { TaskFeedEntry } from "../fleet/useFleet";

type FeedTab = "messages" | "activity";

interface FeedViewProps {
  messages: MessageEvent[];
  commands: CommandEvent[];
  feed: FleetEvent[];
  taskFeed: TaskFeedEntry[];
  /// The live panes, orch first (D-247).
  roster?: PaneId[];
}

export function FeedView({ messages, commands, feed, taskFeed, roster }: FeedViewProps) {
  const [tab, setTab] = useState<FeedTab>("messages");
  return (
    <div className="feed-view">
      <div className="feed-view__tabs" role="tablist">
        <button
          role="tab"
          aria-selected={tab === "messages"}
          className={`feed-view__tab ${tab === "messages" ? "feed-view__tab--active" : ""}`}
          onClick={() => setTab("messages")}
        >
          Messages
        </button>
        <button
          role="tab"
          aria-selected={tab === "activity"}
          className={`feed-view__tab ${tab === "activity" ? "feed-view__tab--active" : ""}`}
          onClick={() => setTab("activity")}
        >
          Activity
        </button>
      </div>
      <div className={`feed-view__panel ${tab === "messages" ? "" : "is-hidden"}`}>
        <MessageFeed messages={messages} commands={commands} roster={roster} />
      </div>
      <div className={`feed-view__panel ${tab === "activity" ? "" : "is-hidden"}`}>
        <EventFeed feed={feed} tasks={taskFeed} />
      </div>
    </div>
  );
}
