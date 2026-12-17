import { openUrl } from "@tauri-apps/plugin-opener";
import type { Article } from "@/lib/types";

export function NewsTile({ article }: { article: Article | null }) {
  if (!article) {
    return <p className="dt-muted">Add news feeds in Hub.</p>;
  }
  return (
    <button type="button" className="dt-hit dt-hit--row" onClick={() => void openUrl(article.url)}>
      {article.image_url ? <img src={article.image_url} alt="" className="dt-thumb" /> : null}
      <span className="dt-hit__copy">
        <strong>{article.title}</strong>
        <em>{article.source ?? "News"}</em>
      </span>
    </button>
  );
}
