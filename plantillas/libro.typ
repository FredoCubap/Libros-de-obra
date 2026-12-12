#set page(
  width: 210mm,
  height: 297mm,
  margin: (top: 20mm, bottom: 20mm, left: 15mm, right: 15mm),
  header: [Libro de Obra — {{obra.nombre}}],
  footer: align(center + horizon)[Folio #context counter(page).display() — Hash SHA-256: {{hash_primera_entrada}}],
)
#set text(font: "Segoe UI", size: 10pt)

#show heading: set align(center)

#show image: it => {
  align(center + horizon)[#it]
}

= {{obra.nombre}}

*Ubicación:* {{obra.ubicacion}} \
*Propietario:* {{obra.propietario}} \
*Contratista:* {{obra.contratista}} \
*Director de obra:* {{obra.director_obra}}

#v(1cm)

{{contenido_dinamico}}