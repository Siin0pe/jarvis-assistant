# Revision sheet or exercises from a course: which tools, in which order.

1. Find the course file. When the user names the course open in Word or PowerPoint, office.list_open gives its full path.
2. study.read_course with that path: the course's text, with its source pages.
3. Compose the sheet from that text, each point with its source page.
4. study.write_sheet writes it as a Word file, next to the course unless the user names another place. For exercises and their correction, study.write_exercises.
5. To change the sheet afterwards, docx.read_file then docx.edit_file on the file written.
