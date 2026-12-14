#set page(
  width: 210mm,
  height: 297mm,
  margin: (top: 18mm, bottom: 22mm, left: 18mm, right: 18mm),
  footer: align(center + horizon)[#text(size: 8pt, fill: gray)[Folio #context counter(page).display() · {{hash_corto}}]],
)
#set text(font: "Segoe UI", size: 10pt)
#set par(leading: 0.55em, spacing: 0.45em)

#show heading: set align(left)
#show heading.where(level: 1): set text(size: 16pt, weight: "bold")
#show heading.where(level: 2): set text(size: 12pt, weight: "bold")

{{contenido_dinamico}}