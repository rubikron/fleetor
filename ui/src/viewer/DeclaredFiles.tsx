import type { TaskRecord } from "../fleet/board";
import { declaredFiles } from "../fleet/overlap";
import type { PaneId } from "../fleet/types";

type Props = { board: TaskRecord[]; lineage: string | null | undefined; seats: PaneId[] };

const trim = (path: string) => path.trim().replace(/^(\.\/)+/, "").replace(/\/+$/, "");
const within = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);
const short = (seat: PaneId) => seat.replace("worker-", "w-");

/// Each seat's declared files from its open claims; a row two seats cover reads as a clash.
export function DeclaredFiles({ board, lineage, seats }: Props) {
  const claims = seats.map((seat) => ({
    seat,
    files: board
      .filter((r) => r.status === "in-progress" && r.owner?.pane === seat && r.owner.lineage === lineage)
      .flatMap((r) => declaredFiles(r).map(trim).filter(Boolean)),
  }));
  const paths = [...new Set(claims.flatMap((c) => c.files))].sort();
  if (paths.length === 0) return null;
  return (
    <section className="declared">
      <div className="declared__head">
        Declared files <span className="declared__from">from the claims</span>
      </div>
      <table className="declared__table">
        <thead>
          <tr>
            <th>file</th>
            {seats.map((s) => (
              <th key={s} title={s}>
                {short(s)}
              </th>
            ))}
            <th />
          </tr>
        </thead>
        <tbody>
          {paths.map((path) => {
            const holds = claims.map((c) => c.files.some((f) => within(path, f)));
            const count = holds.filter(Boolean).length;
            return (
              <tr key={path} className={count > 1 ? "declared__clash" : undefined}>
                <td>{path}</td>
                {claims.map((c, i) => (
                  <td key={c.seat}>{holds[i] && <span className="declared__mark" role="img" aria-label="declared" />}</td>
                ))}
                <td>{count === 2 ? "both" : count > 2 ? `${count} seats` : ""}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}
