//! The calendars and address books and what is in them. All of it can be fetched again.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, OptionalExtension};

use super::{Broken, Store};
use crate::cal::dav::Item;
use crate::cal::faces::Face;
use crate::cal::{dates, Calendar, Found, Kind};

fn as_number(kind: Kind) -> i64 {
    match kind {
        Kind::Dates => 0,
        Kind::People => 1,
    }
}

fn hex(color: [u8; 3]) -> i64 {
    let [r, g, b] = color.map(i64::from);
    r << 16 | g << 8 | b
}

impl Store {
    /// The account has these calendars now; whether that is news. One that
    /// stays keeps its number, one that is gone takes everything along.
    pub fn set_calendars(
        &mut self,
        account: u32,
        kind: Kind,
        found: &[Found],
    ) -> Result<bool, Broken> {
        let tx = self.conn.transaction()?;
        let mut news = 0;
        for one in found {
            news += tx.execute(
                "INSERT INTO calendar (account_id, href, name, color, kind, writable)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (account_id, href) DO UPDATE SET
                     name = excluded.name, color = excluded.color,
                     writable = excluded.writable
                 WHERE name IS NOT excluded.name OR color IS NOT excluded.color
                     OR writable IS NOT excluded.writable",
                params![
                    account,
                    one.href,
                    one.name,
                    one.color.map(hex),
                    as_number(kind),
                    one.writable
                ],
            )?;
        }
        let known: Vec<(i64, String)> = tx
            .prepare("SELECT id, href FROM calendar WHERE account_id = ?1 AND kind = ?2")?
            .query_map(params![account, as_number(kind)], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (id, href) in known {
            if !found.iter().any(|f| f.href == href) {
                news += tx.execute("DELETE FROM calendar WHERE id = ?1", [id])?;
            }
        }
        tx.commit()?;
        Ok(news > 0)
    }

    /// Those of other accounts go.
    pub fn keep_only_calendars(&mut self, kind: Kind, accounts: &[u32]) -> Result<(), Broken> {
        let known: Vec<u32> = self
            .conn
            .prepare("SELECT DISTINCT account_id FROM calendar WHERE kind = ?1")?
            .query_map([as_number(kind)], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for account in known.iter().filter(|a| !accounts.contains(a)) {
            let gone = "DELETE FROM calendar WHERE account_id = ?1 AND kind = ?2";
            self.conn.execute(gone, params![account, as_number(kind)])?;
        }
        Ok(())
    }

    pub fn calendars(&self) -> Result<Vec<Calendar>, Broken> {
        let mut all = self.conn.prepare(
            "SELECT id, account_id, name, color, shown, kind, writable FROM calendar
             ORDER BY account_id, name COLLATE NOCASE, id",
        )?;
        let all = all.query_map([], |row| {
            let color: Option<i64> = row.get(3)?;
            Ok(Calendar {
                id: row.get(0)?,
                account: row.get(1)?,
                name: row.get(2)?,
                color: color.map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]),
                shown: row.get(4)?,
                kind: match row.get(5)? {
                    0 => Kind::Dates,
                    _ => Kind::People,
                },
                writable: row.get(6)?,
            })
        })?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    pub fn show_calendar(&mut self, id: i64, shown: bool) -> Result<(), Broken> {
        let sql = "UPDATE calendar SET shown = ?2 WHERE id = ?1";
        self.conn.execute(sql, params![id, shown])?;
        Ok(())
    }

    /// Its number, and the version that is here whole.
    pub fn calendar_at(
        &self,
        account: u32,
        href: &str,
    ) -> Result<Option<(i64, Option<String>)>, Broken> {
        let sql = "SELECT id, tag FROM calendar WHERE account_id = ?1 AND href = ?2";
        let row = self.conn.query_row(sql, params![account, href], |row| {
            Ok((row.get(0)?, row.get(1)?))
        });
        Ok(row.optional()?)
    }

    pub fn calendar_is(&mut self, id: i64, tag: Option<&str>) -> Result<(), Broken> {
        let sql = "UPDATE calendar SET tag = ?2 WHERE id = ?1";
        self.conn.execute(sql, params![id, tag])?;
        Ok(())
    }

    /// What has to be fetched, and what is not there any more.
    pub fn compare_events(
        &self,
        calendar: i64,
        there: &[(String, String)],
    ) -> Result<(Vec<String>, Vec<String>), Broken> {
        let mut here: HashMap<String, String> = self
            .conn
            .prepare("SELECT href, tag FROM event WHERE calendar_id = ?1")?
            .query_map([calendar], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut new = Vec::new();
        for (href, tag) in there {
            if here.remove(href).as_ref() != Some(tag) {
                new.push(href.clone());
            }
        }
        Ok((new, here.into_keys().collect()))
    }

    pub fn drop_events(&mut self, calendar: i64, hrefs: &[String]) -> Result<(), Broken> {
        let tx = self.conn.transaction()?;
        for href in hrefs {
            let sql = "DELETE FROM event WHERE calendar_id = ?1 AND href = ?2";
            tx.execute(sql, params![calendar, href])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn keep_events(&mut self, calendar: i64, items: &[Item]) -> Result<(), Broken> {
        let tx = self.conn.transaction()?;
        for item in items {
            // One nobody can read is kept, but never looked at: else it
            // would be fetched again and again.
            let (first, last) = match dates::span(&item.raw) {
                Some((first, last)) => (number(first), last.map(number)),
                None => (0, Some(0)),
            };
            let id: i64 = tx.query_row(
                "INSERT INTO event (calendar_id, href, tag, raw, first, last)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (calendar_id, href) DO UPDATE SET
                     tag = excluded.tag, raw = excluded.raw,
                     first = excluded.first, last = excluded.last
                 RETURNING id",
                params![calendar, item.href, item.tag, item.raw, first, last],
                |row| row.get(0),
            )?;
            match &item.face {
                None => tx.execute("DELETE FROM face WHERE event_id = ?1", [id])?,
                Some(Face::Here(data)) => tx.execute(
                    "INSERT OR REPLACE INTO face (event_id, data, wanted) VALUES (?1, ?2, 0)",
                    params![id, data],
                )?,
                // The one that is here stays until the new one is.
                Some(Face::At { address, cut }) => tx.execute(
                    "INSERT INTO face (event_id, address, cut, wanted) VALUES (?1, ?2, ?3, 1)
                     ON CONFLICT (event_id) DO UPDATE SET
                         address = excluded.address, cut = excluded.cut, wanted = 1",
                    params![id, address, cut],
                )?,
            };
        }
        tx.commit()?;
        Ok(())
    }

    /// What may take place on these days in the calendars that show: its
    /// number, its calendar, its text.
    pub fn events(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<(i64, i64, String)>, Broken> {
        let mut all = self.conn.prepare(
            "SELECT event.id, calendar_id, raw FROM event
             JOIN calendar ON calendar.id = calendar_id
             WHERE kind = 0 AND shown AND first <= ?2 AND (last IS NULL OR last >= ?1)",
        )?;
        let all = all.query_map([number(from), number(to)], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    /// Where a calendar is: its account, and its place there.
    pub fn calendar_place(&self, id: i64) -> Result<Option<(u32, String)>, Broken> {
        let sql = "SELECT account_id, href FROM calendar WHERE id = ?1 AND kind = 0";
        let row = self
            .conn
            .query_row(sql, [id], |row| Ok((row.get(0)?, row.get(1)?)));
        Ok(row.optional()?)
    }

    /// An appointment as it came, and the calendar it is in.
    pub fn event(&self, id: i64) -> Result<Option<(i64, Item)>, Broken> {
        let sql = "SELECT calendar_id, event.href, event.tag, raw FROM event
             JOIN calendar ON calendar.id = calendar_id WHERE event.id = ?1 AND kind = 0";
        let row = self.conn.query_row(sql, [id], |row| {
            let item = Item {
                href: row.get(1)?,
                tag: row.get(2)?,
                raw: row.get(3)?,
                face: None,
            };
            Ok((row.get(0)?, item))
        });
        Ok(row.optional()?)
    }

    /// Every contact.
    pub fn contacts(&self) -> Result<Vec<Card>, Broken> {
        let mut all = self.conn.prepare(
            "SELECT event.id, calendar_id, raw, data FROM event
             JOIN calendar ON calendar.id = calendar_id
             LEFT JOIN face ON event_id = event.id WHERE kind = 1",
        )?;
        let all = all.query_map([], |row| {
            Ok(Card {
                id: row.get(0)?,
                book: row.get(1)?,
                raw: row.get(2)?,
                face: row.get(3)?,
            })
        })?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    /// A picture of this account's contacts that is not here yet.
    pub fn face_wanted(&self, account: u32) -> Result<Option<Wanted>, Broken> {
        let sql = "SELECT event_id, address, cut FROM face
             JOIN event ON event.id = event_id
             JOIN calendar ON calendar.id = calendar_id
             WHERE wanted AND address IS NOT NULL AND account_id = ?1 LIMIT 1";
        let row = self.conn.query_row(sql, [account], |row| {
            Ok(Wanted {
                contact: row.get(0)?,
                address: row.get(1)?,
                cut: row.get(2)?,
            })
        });
        Ok(row.optional()?)
    }

    /// `None`: there is none to be had there.
    pub fn keep_face(&mut self, contact: i64, data: Option<&[u8]>) -> Result<(), Broken> {
        let sql = "UPDATE face SET data = ?2, wanted = 0 WHERE event_id = ?1";
        self.conn.execute(sql, params![contact, data])?;
        Ok(())
    }
}

/// A contact as it is kept: its number, its address book, its text, and a
/// small picture.
pub struct Card {
    pub id: i64,
    pub book: i64,
    pub raw: String,
    pub face: Option<Vec<u8>>,
}

pub struct Wanted {
    pub contact: i64,
    pub address: String,
    pub cut: Option<String>,
}

/// Days since the year 1.
fn number(day: NaiveDate) -> i64 {
    day.num_days_from_ce().into()
}
