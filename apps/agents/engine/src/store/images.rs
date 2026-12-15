//! The images a Project keeps, those a message carries and those a tool
//! answered with, in one ledger, and the Visuals its items name: what the
//! sweep of what no message carried reads.

use super::{column, json};
use crate::model::{Image, ImageId, ItemId, ToolContent, VisualId};
use banda_kernel::{Error, Participant, Refusal};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashSet;

/// Keeps what an image a message will carry is, and who added it.
pub fn attach_image(
    sql: &Connection,
    image: &Image,
    author: Participant,
    at: i64,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_images (id, mime, name, size, author, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            image.id,
            image.mime,
            image.name,
            image.size,
            json(&author)?,
            at
        ],
    )?;
    Ok(())
}

/// Lets go of the images added before `before` that no message carried,
/// and answers which they were.
pub fn drop_unsent_images(sql: &Connection, before: i64) -> Result<Vec<ImageId>, Error> {
    let mut dropped = sql.prepare(
        "DELETE FROM agents_images WHERE item IS NULL AND added_at < ?1
         AND NOT EXISTS (
           SELECT 1 FROM agents_items, json_each(agents_items.body, '$.images') AS image
           WHERE json_extract(image.value, '$.id') = agents_images.id
         )
         AND NOT EXISTS (
           SELECT 1 FROM agents_items, json_each(agents_items.body, '$.content') AS part
           WHERE json_extract(part.value, '$.kind') = 'image'
             AND json_extract(part.value, '$.image.id') = agents_images.id
         ) RETURNING id",
    )?;
    let ids = dropped.query_map(params![before], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Every image the Project keeps.
pub fn image_ids(sql: &Connection) -> Result<HashSet<ImageId>, Error> {
    let mut all = sql.prepare("SELECT id FROM agents_images")?;
    let ids = all.query_map([], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Every Visual an item of the Project names (ADR 0037).
pub fn visual_ids(sql: &Connection) -> Result<HashSet<VisualId>, Error> {
    let mut named = sql.prepare(
        "SELECT json_extract(body, '$.visual') FROM agents_items \
         WHERE json_extract(body, '$.kind') = 'visual'",
    )?;
    let ids = named.query_map([], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// The images `author` added for a message and no message carries yet, in
/// the order given.
pub fn unsent_images(
    sql: &Connection,
    ids: &[ImageId],
    author: Participant,
) -> Result<Vec<Image>, Error> {
    let mut images = Vec::with_capacity(ids.len());
    for id in ids {
        let found = sql
            .query_row(
                "SELECT mime, name, size, author, item FROM agents_images WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        Image {
                            id: *id,
                            mime: row.get(0)?,
                            name: row.get(1)?,
                            size: row.get(2)?,
                        },
                        column::<Participant>(row, 3)?,
                        row.get::<_, Option<ItemId>>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((image, added_by, carried)) = found else {
            return Err(
                Refusal::not_found("An image this message carries is gone. Add it again.").into(),
            );
        };
        if added_by != author || carried.is_some() {
            return Err(Refusal::invalid("This message cannot carry that image.").into());
        }
        images.push(image);
    }
    Ok(images)
}

/// Gives `item` its images.
pub fn carry_images(sql: &Connection, images: &[Image], item: ItemId) -> Result<(), Error> {
    for image in images {
        sql.execute(
            "UPDATE agents_images SET item = ?2 WHERE id = ?1",
            params![image.id, item],
        )?;
    }
    Ok(())
}

/// Keep tool images in the same ledger as message images, linked to the
/// tool item so ordinary attachment sweeps do not remove them.
pub fn tool_images(
    sql: &Connection,
    content: &[ToolContent],
    item: ItemId,
    author: Participant,
    at: i64,
) -> Result<(), Error> {
    // A content update replaces the previous result. Its images wait a
    // day like unused attachments; references in surviving forks protect
    // them during the sweep.
    sql.execute(
        "UPDATE agents_images SET item = NULL, added_at = ?2 WHERE item = ?1",
        params![item, at],
    )?;
    for part in content {
        if let ToolContent::Image { image } = part {
            attach_image(sql, image, author, at)?;
            carry_images(sql, std::slice::from_ref(image), item)?;
        }
    }
    Ok(())
}

/// An image's kind, if the Project keeps it.
pub fn image_kind(sql: &Connection, id: ImageId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT mime FROM agents_images WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?)
}
