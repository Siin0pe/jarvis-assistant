# Revision sheet or exercises from a course: which tools, in which order.

1. Find the course file. When the user names the course open in Word or PowerPoint, office.list_open gives its full path.
2. study.read_course with that path: the course's text, with its source pages.
3. Fill the sheet's fields from that text, each section with its source page. The plugin lays it out.
4. study.write_sheet writes it as a PDF, next to the course unless the user names another place; Word, Markdown or a web page when the user asks. For exercises and their correction, study.write_exercises. Give the document's `language` ("fr" or "en"): the user's.
5. To change a Word sheet afterwards, docx.read_file then docx.edit_file on the file written.
