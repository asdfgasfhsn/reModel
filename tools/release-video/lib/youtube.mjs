// youtube.txt: the title and description (with the CHANGELOG link) the owner pastes
// into YouTube by hand. Pure; tested. No chapters: YouTube needs at least three, each
// 10 s or longer, and a 20 to 30 s video cannot hold them.
export const LINK_LABEL = 'Everything in this release:';   // the template in docs/release-video.md

export function youtubeText(data) {
  const v = data.version;
  const title = `reModel ${v}: ${data.title.text}`;
  const repo = data.repo.text.replace(/^https?:\/\//, '');
  const link = `https://${repo}/blob/v${v}/CHANGELOG.md`;
  const lines = [data.hook.lead?.text, ...(data.end.lines || []).map(l => l.text)].filter(Boolean);
  const text = `TITLE\n${title}\n\nDESCRIPTION\n${lines.join('\n')}\n\n${LINK_LABEL} ${link}\n`;
  return { title, link, text, notes: [] };
}
