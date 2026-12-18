package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.APP_CHANGELOG
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text

/** 应用内更新日志，与 CHANGELOG.md 同源维护，避免「关于」页缺失版本记录。 */
@Composable
fun ChangelogScreen(state: QraftState, strings: Strings) {
    Column(Modifier.fillMaxSize().background(Linear.Canvas)) {
        PageTopBar(
            title = strings.t("更新日志", "Changelog"),
            onBack = { state.back() },
            backDescription = strings.t("返回", "Back"),
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = Linear.Gutter, end = Linear.Gutter, top = 8.dp, bottom = 28.dp),
        ) {
            items(APP_CHANGELOG, key = { it.version }) { entry ->
                QraftCard(Modifier.fillMaxWidth().padding(bottom = 12.dp), contentPadding = PaddingValues(14.dp)) {
                    Row(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            text = "v${entry.version}",
                            style = Linear.Title,
                            color = Linear.Ink,
                            modifier = Modifier.weight(1f),
                        )
                        Text(entry.date, style = Linear.MetaSmall, color = Linear.Ink3)
                    }
                    Text(
                        text = entry.summary.pick(strings.language),
                        style = Linear.Subtitle,
                        color = Linear.Ink2,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                    Column(
                        modifier = Modifier.padding(top = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        entry.changes.forEach { change ->
                            Row() {
                                Text("•", style = Linear.Body, color = Linear.Ink3)
                                Text(
                                    text = change.pick(strings.language),
                                    style = Linear.Body,
                                    color = Linear.Ink,
                                    modifier = Modifier.padding(start = 8.dp).weight(1f),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun cn.wait.qraft.mobile.core.LText.pick(language: AppLanguage): String =
    if (language == AppLanguage.En) en else zh
