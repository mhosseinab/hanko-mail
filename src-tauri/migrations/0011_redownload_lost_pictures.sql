-- Pictures written into a mail (data: images) were once removed when it was saved. Drop the saved
-- copy of IMAP mail that lost one (more <img than src= in its HTML), so it is downloaded again and
-- shows them. POP3 mail may exist only on this computer and keeps its copy.
DELETE FROM bodies
 WHERE html LIKE '%<img%'
   AND (length(html) - length(replace(html, '<img', ''))) / 4
       > (length(html) - length(replace(html, ' src="', ''))) / 6
   AND message_id IN (SELECT message_id FROM message_folders WHERE uid IS NOT NULL)
   AND message_id NOT IN (SELECT message_id FROM pop3_messages WHERE message_id IS NOT NULL);
