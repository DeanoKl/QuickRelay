import { ClockOverlay, CounterOverlay, PreviewOverlay, StatusOverlay, type OverlayDeck } from "../app/Overlays";
import { overlayDeck } from "../app/adapt";

/**
 * The final step: Rocket League itself, with the app's four overlay windows on top
 * in the corners they default to. This is the moment the product exists for, so it
 * is the real game and the real windows, not a drawn stand-in.
 *
 * The capture (`public/rocket-league-match.jpg`) is by The Bearded Clock, licensed
 * CC BY-ND 2.0; the credit is rendered on the page and in the footer.
 */
type Props = {
  story: {
    overlayOpen: boolean;
    overlayDir: "Up" | "Down" | "Left" | "Right" | null;
    overlaySelected: number;
    overlayLocked: boolean;
    score: number;
    matchSent: boolean;
  };
};

export function MatchReplica({ story }: Props) {
  const deck: OverlayDeck = overlayDeck(story, true);

  return (
    <div className="qr-match">
      <img
        className="qr-match__shot"
        src="./rocket-league-match.jpg"
        alt="A Rocket League match: the ball over a blue team car on the pitch"
        width={1024}
        height={576}
        loading="lazy"
        decoding="async"
      />
      <span className="qr-match__scrim" aria-hidden="true" />

      <StatusOverlay deck={deck} />
      <PreviewOverlay deck={deck} />
      <ClockOverlay deck={deck} />
      <CounterOverlay deck={deck} />

      <ol className="qr-match__chat" aria-label="In-game chat">
        <li>
          <b data-me="true">You</b> <span>Centering!</span>
        </li>
        <li>
          <b>Kestrel</b> <span>I got it!</span>
        </li>
        {story.matchSent && (
          <li>
            <b data-me="true">You</b> <span data-new="true">Great pass!</span>
          </li>
        )}
      </ol>

      {story.matchSent && (
        <div className="qr-match__toast" role="status">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M22 2 11 13M22 2l-7 20-4-9-9-4z" />
          </svg>
          <span>Sent to Team</span>
        </div>
      )}

      <p className="qr-match__credit">
        Rocket League capture:{" "}
        <a href="https://www.flickr.com/photos/143503895@N07/33093619483" rel="noopener noreferrer">
          The Bearded Clock
        </a>{" "}
        · CC BY-ND 2.0
      </p>
    </div>
  );
}
