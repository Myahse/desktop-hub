export function PhotoTile({ url }: { url: string }) {
  if (url.trim()) {
    return <img src={url} alt="" className="dt-photo" />;
  }
  return (
    <div className="dt-photo dt-photo--empty">
      <span>Photo</span>
      <em>Paste an image URL in Hub later</em>
    </div>
  );
}
