/** Core island UX modes — features/states, not visual effects. */
export type IslandExpandTrigger = "hover" | "click";

export type IslandPinMode = "none" | "performance" | "network";

export type IslandBehaviorState = {
  /** User pinned expanded / a feature mode */
  pinned: boolean;
  pinMode: IslandPinMode;
  expandTrigger: IslandExpandTrigger;
  /** Collapse to compact pill when no active scene */
  autoHide: boolean;
};

export const DEFAULT_ISLAND_BEHAVIOR: IslandBehaviorState = {
  pinned: false,
  pinMode: "none",
  expandTrigger: "hover",
  autoHide: true,
};
