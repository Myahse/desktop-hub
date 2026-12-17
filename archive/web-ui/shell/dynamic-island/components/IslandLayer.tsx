import type { ReactNode } from "react";

type Props = {
  expanded: boolean;
  compact: ReactNode;
  expandedContent: ReactNode;
};

export function IslandLayer({ expanded, compact, expandedContent }: Props) {
  return (
    <div className="di-hub__layers">
      <div className={`di-hub__layer di-hub__layer--compact${expanded ? " is-hidden" : " is-visible"}`}>
        {compact}
      </div>
      <div className={`di-hub__layer di-hub__layer--expanded${expanded ? " is-visible" : " is-hidden"}`}>
        {expandedContent}
      </div>
    </div>
  );
}
