export function QuoteTile({ quote }: { quote: string }) {
  const text =
    quote.trim() ||
    "Add your quote in Hub → edit desktop → select this tile (coming soon).";
  return <blockquote className="dt-quote">{text}</blockquote>;
}
