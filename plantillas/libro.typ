#set page(
  width: 210mm,
  height: 297mm,
  margin: (top: 18mm, bottom: 18mm, left: 15mm, right: 15mm),
  header: [Libro de Obra — {{obra.nombre}}],
  footer: align(center + horizon)[Folio #context counter(page).display() · {{hash_corto}}],
)
#set text(font: "Segoe UI", size: 10pt)

#show heading: set align(left)
#show heading.where(level: 1): set text(size: 16pt, weight: "bold")
#show heading.where(level: 2): set text(size: 12pt, weight: "bold")

{{contenido_dinamico}}