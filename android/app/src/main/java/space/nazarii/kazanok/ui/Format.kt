package space.nazarii.kazanok.ui

import java.text.NumberFormat
import java.time.LocalDate
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.util.Locale

/** "12,34 zł" — the server stores PLN, and that does not change with the UI language. */
fun money(value: Double?): String {
    val n = NumberFormat.getNumberInstance(Locale.getDefault()).apply {
        minimumFractionDigits = 2
        maximumFractionDigits = 2
    }
    return n.format(value ?: 0.0) + " zł"
}

/** "Субота, 29 листопада" — localized, first letter up. */
fun dayLabel(date: LocalDate): String =
    date.format(DateTimeFormatter.ofPattern("EEEE, d MMMM", Locale.getDefault()))
        .replaceFirstChar { it.titlecase(Locale.getDefault()) }

/** "29.11" for the plan's day column. */
fun shortDate(date: LocalDate): String =
    date.format(DateTimeFormatter.ofPattern("d.MM", Locale.getDefault()))

/** "СБ" / "SAT" — the plan's weekday column. */
fun weekday(date: LocalDate): String =
    date.format(DateTimeFormatter.ofPattern("EEE", Locale.getDefault())).uppercase(Locale.getDefault())

/** "Листопад 2026" for the receipts and stats month switcher. */
fun monthLabel(month: YearMonth): String =
    month.format(DateTimeFormatter.ofPattern("LLLL yyyy", Locale.getDefault()))
        .replaceFirstChar { it.titlecase(Locale.getDefault()) }

/** "2" / "1,5" — quantities as the server sends them. */
fun qtyLabel(value: Double?): String {
    if (value == null) return ""
    val n = NumberFormat.getNumberInstance(Locale.getDefault()).apply { maximumFractionDigits = 2 }
    return n.format(value)
}

/** "0.5" / "1.5" / "2" — portions keep half steps instead of truncating to an int. */
fun portionsLabel(value: Double): String = qtyLabel(value)

/** "30.12.2026 14:05" — when the last successful sync happened. */
fun syncStamp(ms: Long): String =
    java.time.Instant.ofEpochMilli(ms)
        .atZone(java.time.ZoneId.systemDefault())
        .format(DateTimeFormatter.ofPattern("dd.MM.yyyy HH:mm", Locale.getDefault()))
