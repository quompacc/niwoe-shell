//! The calendars and address books and what is in them. All of it can be fetched again.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, OptionalExtension};

use super::{Broken, Store};
use crate::cal::dav::Item;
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
                "INSERT INTO calendar (account_id, href, name, color, kind)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (account_id, href) DO UPDATE SET
                     name = excluded.name, color = excluded.color
                 WHERE name IS NOT excluded.name OR color IS NOT excluded.color",
                params![
                    account,
                    one.href,
                    one.name,
                    one.color.map(hex),
                    as_number(kind)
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
            "SELECT id, account_id, name, color, shown, kind FROM calendar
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
            tx.execute(
                "INSERT INTO event (calendar_id, href, tag, raw, first, last)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (calendar_id, href) DO UPDATE SET
                     tag = excluded.tag, raw = excluded.raw,
                     first = excluded.first, last = excluded.last",
                params![calendar, item.href, item.tag, item.raw, first, last],
            )?;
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

    /// Every contact: its number, its address book, its text.
    pub fn contacts(&self) -> Result<Vec<(i64, i64, String)>, Broken> {
        let mut all = self.conn.prepare(
            "SELECT event.id, calendar_id, raw FROM event
             JOIN calendar ON calendar.id = calendar_id WHERE kind = 1",
        )?;
        let all = all.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }
}

/// Days since the year 1.
fn number(day: NaiveDate) -> i64 {
    day.num_days_from_ce().into()
}
