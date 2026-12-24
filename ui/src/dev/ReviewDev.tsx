// Dev route for the review sheet until S5's shell merges: ?dev=review[&k=none].
import { ReviewSheet } from "../components/ReviewSheet";
import { noOrder, withOrder } from "./reviewFixtures";

export default function ReviewDev() {
  const none = new URLSearchParams(location.search).get("k") === "none";
  const review = none ? noOrder : withOrder;
  return (
    <div className="rv-overlay">
      <ReviewSheet
        title={none ? "Run of 8 December" : "Relaxed JSON configs"}
        meta={none ? "ended 10:02 · ran 48 m with 2 seats" : "ended 23:10 · ran 2 h 14 m with 4 seats"}
        review={review}
        onClose={() => {}}
      />
    </div>
  );
}
