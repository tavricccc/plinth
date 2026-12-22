import Foundation

/// Things that the "+" menus put into a note.
enum Insertion: CaseIterable {
    case text, heading, page, task, bullet, quote, callout, code, table, rule, photo

    static let groups: [[Insertion]] = [
        [.text, .heading, .page], [.task, .bullet], [.quote, .callout, .code], [.table, .rule, .photo],
    ]

    var title: String {
        switch self {
        case .text: "文字"
        case .heading: "標題"
        case .page: "筆記連結"
        case .task: "待辦"
        case .bullet: "項目清單"
        case .quote: "引用"
        case .callout: "提示框"
        case .code: "程式碼"
        case .table: "表格"
        case .rule: "分隔線"
        case .photo: "照片"
        }
    }

    var symbol: String {
        switch self {
        case .text: "text.alignleft"
        case .heading: "textformat.size"
        case .page: "doc.text"
        case .task: "checklist"
        case .bullet: "list.bullet"
        case .quote: "text.quote"
        case .callout: "lightbulb"
        case .code: "chevron.left.forwardslash.chevron.right"
        case .table: "tablecells"
        case .rule: "minus"
        case .photo: "photo"
        }
    }

    /// Markdown, with a `¦` where the caret goes.
    var template: String {
        switch self {
        case .text, .photo: "¦"
        case .heading: "## ¦"
        case .page: "[[¦"
        case .task: "- [ ] ¦"
        case .bullet: "- ¦"
        case .quote: "> ¦"
        case .callout: "> [!TIP]\n> ¦"
        case .code: "```\n¦\n```"
        case .table: "| ¦ |  |\n| --- | --- |\n|  |  |"
        case .rule: "---\n\n¦"
        }
    }
}
