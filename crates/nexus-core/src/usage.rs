//  _____                                                                  _____
// ( ___ )                                                                ( ___ )
//  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
//  |   |      ***** *     **                                              |   |
//  |   |   ******  **    **** *                                           |   |
//  |   |  **   *  * **    ****                                            |   |
//  |   | *    *  *  **    * *                                             |   |
//  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
//  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
//  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
//  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
//  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
//  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
//  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
//  |   |       *        *** **         *     ***   **      **   ****  **  |   |
//  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
//  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
//  |   | *     **             *****                                       |   |
//  |   | *                                                                |   |
//  |   |  **                                                              |   |
//  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
// (_____)                                                                (_____)
//                                 Put your AIs in the same room

//! Counting what the models Nexus runs have used, month by month.

use crate::model::Budget;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What one AI has used in one month.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    /// The year and month as `YYYYMM`, in UTC.
    pub month: u32,
    pub input: u64,
    pub output: u64,
    pub calls: u64,
    /// Some of it was counted from the text, because the server did not say.
    pub estimated: bool,
}

/// Every AI's usage, by id.
pub type Ledger = BTreeMap<String, Usage>;

impl Usage {
    /// This month's figures: last month's count for nothing.
    pub fn in_month(self, month: u32) -> Self {
        if self.month == month {
            self
        } else {
            Self {
                month,
                ..Self::default()
            }
        }
    }

    pub fn add(&mut self, input: u64, output: u64, estimated: bool) {
        self.input = self.input.saturating_add(input);
        self.output = self.output.saturating_add(output);
        self.calls += 1;
        self.estimated |= estimated;
    }

    /// Why this AI may not be called again this month, if it may not.
    pub fn spent(&self, budget: &Budget) -> Option<&'static str> {
        if budget.tokens > 0 && self.input + self.output >= budget.tokens {
            Some("it has used its tokens for this month. Raise the limit in the AI's settings")
        } else if budget.dollars > 0.0 && budget.cost(self.input, self.output) >= budget.dollars {
            Some("it has reached its spending limit for this month. Raise it in the AI's settings")
        } else {
            None
        }
    }
}

/// The month a moment falls in, as `YYYYMM`.
pub fn month_of(millis: u64) -> u32 {
    // Days since 1 March of year 0 make leap days fall at the end of a year.
    let days = millis / 86_400_000 + 719_468;
    let era = days / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year * 100 + month) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_change_on_the_right_day() {
        assert_eq!(month_of(0), 197_001);
        // 2024-02-29 23:59:59 and the second after it.
        assert_eq!(month_of(1_709_251_199_000), 202_402);
        assert_eq!(month_of(1_709_251_200_000), 202_403);
        // The last second of 2026.
        assert_eq!(month_of(1_798_761_599_000), 202_612);
        assert_eq!(month_of(1_798_761_600_000), 202_701);
    }

    #[test]
    fn limits_stop_a_model_and_reset_with_the_month() {
        let mut used = Usage::default().in_month(202_612);
        used.add(900_000, 100_000, false);
        let tokens = Budget {
            tokens: 1_000_000,
            ..Budget::default()
        };
        assert!(used.spent(&tokens).is_some());
        let dollars = Budget {
            dollars: 5.0,
            price_in: 3.0,
            price_out: 15.0,
            ..Budget::default()
        };
        // 0.9 million in at 3, 0.1 million out at 15: 4.20.
        assert!(used.spent(&dollars).is_none());
        used.add(0, 60_000, false);
        assert!(used.spent(&dollars).is_some());
        assert!(used.in_month(202_701).spent(&tokens).is_none());
    }
}
