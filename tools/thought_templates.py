"""思考タブの感情の文（"He was angry after getting into an argument."）のテンプレートを作る。

ゲームは「主語 + is/was/felt/feels/is in/was in + 感情 + きっかけ」で1文を組み立てる。
感情の語は実行ファイルの一覧（約130語）、きっかけの句は文テンプレートの group e44340 が訳す。
"{1} was {2} {3}." のように差し込みを並べるとふつうの文まで飲み込むので、感情の語ごとにテンプレートを作る。

使い方: python -I -X utf8 tools/thought_templates.py
出力: translations/thoughts.tsv（build.py が文のファイルとして読む）
"""
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "translations" / "thoughts.tsv"

# 実行ファイルの感情の語（"dwelling upon " の前後に並んでいる）と、「た・ている」の前に来る述語の形。
# 辞書の訳に「を感じた」を付けるだけでは「疑わしいを感じた」のようになるので、語ごとに述語で持つ
EMOTIONS = {
    "grim satisfaction": "暗い満足感を覚え",
    "horrified": "戦慄し",
    "shocked": "衝撃を受け",
    "alarmed": "危機感を覚え",
    "suspicious": "疑いを抱い",
    "fondness": "愛着を覚え",
    "grumpy": "不機嫌になっ",
    "grouchy": "機嫌を損ね",
    "satisfied": "満足し",
    "annoyed": "苛立ちを覚え",
    "affection": "愛情を感じ",
    "adoration": "崇拝の念を抱い",
    "admiration": "称賛の念を抱い",
    "accepting": "受け入れる気持ちになっ",
    "vengeful": "復讐心を抱い",
    "love": "愛を感じ",
    "blissful": "幸福を感じ",
    "joy": "喜びを感じ",
    "sad": "悲しみを感じ",
    "gaiety": "陽気な気分になっ",
    "excited": "興奮し",
    "triumph": "勝利の喜びに浸っ",
    "bitter": "苦々しく思っ",
    "awe": "畏敬の念を抱い",
    "aversion": "嫌悪感を抱い",
    "astonished": "ひどく驚い",
    "aroused": "欲情し",
    "apathetic": "無気力になっ",
    "anxious": "不安を感じ",
    "anguish": "苦悩し",
    "angry": "怒りを感じ",
    "amused": "面白がっ",
    "ambivalent": "複雑な気持ちになっ",
    "amazed": "驚嘆し",
    "alienated": "疎外感を覚え",
    "agony": "苦痛にさいなまれ",
    "aggravated": "腹を立て",
    "agitated": "動揺し",
    "eager": "意気込ん",
    "distressed": "思い悩ん",
    "displeasure": "不快感を覚え",
    "dismayed": "うろたえ",
    "dislike": "反感を覚え",
    "disillusioned": "幻滅し",
    "disgusted": "うんざりし",
    "disappointed": "失望し",
    "despair": "絶望し",
    "delighted": "うれしく思っ",
    "dejected": "落胆し",
    "content": "満ち足りた気持ちになっ",
    "contemptuous": "軽蔑の念を抱い",
    "confused": "混乱し",
    "caring": "いたわりの気持ちを抱い",
    "bored": "退屈し",
    "gratitude": "感謝の念を抱い",
    "glum": "ふさぎ込ん",
    "gloomy": "陰鬱な気分になっ",
    "gleeful": "大喜びし",
    "frustrated": "もどかしさを感じ",
    "frightened": "怯え",
    "free": "解放感を覚え",
    "ferocity": "荒々しい衝動を覚え",
    "afraid": "恐怖を感じ",
    "exhilarated": "爽快感を覚え",
    "exasperated": "業を煮やし",
    "enjoyment": "楽しさを感じ",
    "empty": "虚しさを感じ",
    "empathy": "共感を覚え",
    "embarrassed": "恥ずかしさを感じ",
    "elated": "有頂天になっ",
    "lustful": "情欲を覚え",
    "lonely": "孤独を感じ",
    "loathing": "憎悪を感じ",
    "jubilant": "歓喜し",
    "jovial": "陽気になっ",
    "jolly": "愉快な気分になっ",
    "isolated": "孤立感を覚え",
    "irritated": "いらだちを感じ",
    "interested": "興味を抱い",
    "insulted": "侮辱されたと感じ",
    "humiliated": "屈辱を感じ",
    "hopeless": "絶望的な気持ちになっ",
    "hope": "希望を感じ",
    "hateful": "憎しみを抱い",
    "happy": "幸せを感じ",
    "guilty": "罪悪感を覚え",
    "regretful": "後悔し",
    "relieved": "安堵し",
    "rejected": "拒絶されたと感じ",
    "enraptured": "陶酔し",
    "proud": "誇らしさを感じ",
    "pleasure": "喜びを感じ",
    "passionate": "情熱を燃やし",
    "patient": "辛抱強い気持ちになっ",
    "panicked": "パニックに陥っ",
    "outraged": "激怒し",
    "optimistic": "楽観的な気持ちになっ",
    "nostalgic": "懐かしさを感じ",
    "nervous": "緊張し",
    "mortified": "ひどい屈辱を感じ",
    "miserable": "みじめな気持ちになっ",
    "wonder": "感嘆し",
    "unhappy": "不幸だと感じ",
    "uneasy": "胸騒ぎを覚え",
    "thrilled": "わくわくし",
    "terrified": "恐怖におののい",
    "tenderness": "優しい気持ちになっ",
    "sympathy": "同情し",
    "ashamed": "恥じ入っ",
    "shaken": "心を揺さぶられ",
    "servile": "卑屈な気持ちになっ",
    "self-pity": "自己憐憫に浸っ",
    "indignant": "憤りを感じ",
    "restless": "落ち着かない気持ちになっ",
    "resentful": "恨みを抱い",
    "repentant": "悔い改める気持ちになっ",
    "remorseful": "良心の呵責を感じ",
    "euphoric": "多幸感に包まれ",
    "pessimistic": "悲観的な気持ちになっ",
    "enthusiastic": "熱狂し",
    "doubt": "疑念を抱い",
    "expectant": "期待に胸をふくらませ",
    "defeated": "敗北感を覚え",
    "existential crisis": "実存的危機に陥っ",
    "zealous": "熱意を燃やし",
    "wrathful": "激しい怒りを感じ",
    "worried": "心配し",
}

# be / feel を伴わず、それだけで述語になる語（現在形、過去形、述語の形）
VERBS = [("rages", "raged", "激怒し"), ("grieves", "grieved", "悲嘆に暮れ"), ("panics", "panicked", "パニックに陥っ")]

# 主語（英語、日本語、be 動詞の現在形・過去形）
SUBJECTS = [
    ("He", "彼", "is", "was"),
    ("She", "彼女", "is", "was"),
    ("It", "それ", "is", "was"),
    ("They", "彼ら", "are", "were"),
    ("You", "あなた", "are", "were"),
]


def conjugate(stem):
    """述語の形から（過去の状態、現在の状態、過去の出来事）を作る"""
    if stem.endswith("ん"):
        return stem + "でいた", stem + "でいる", stem + "だ"
    return stem + "ていた", stem + "ている", stem + "た"


def main():
    rows = []
    # きっかけの句（{1}）は "after …" / "dwelling upon …" など。e44340 の文テンプレートが訳す
    for emotion, stem in EMOTIONS.items():
        was, now, did = conjugate(stem)
        for subj, sja, pres, past in SUBJECTS:
            for head, ja in (
                (f"{past} {emotion}", was), (f"{pres} {emotion}", now),
                (f"{past} in {emotion}", was), (f"{pres} in {emotion}", now),
                (f"felt {emotion}", did), (f"feels {emotion}", now),
            ):
                rows.append((f"{subj} {head} {{1}}.", f"{sja}は{{1}}、{ja}。"))
                rows.append((f"{subj} {head}.", f"{sja}は{ja}。"))
    for present, past_form, stem in VERBS:
        _, now, did = conjugate(stem)
        for subj, sja, _, _ in SUBJECTS:
            for verb, ja in ((present, now), (past_form, did)):
                rows.append((f"{subj} {verb} {{1}}.", f"{sja}は{{1}}、{ja}。"))
                rows.append((f"{subj} {verb}.", f"{sja}は{ja}。"))
    # 思い出にひたる形（きっかけの句として使われる）
    rows += [
        ("dwelling upon {1}", "{1}、そのことを思い返し"),
        ("remembering {1}", "{1}、そのことを思い出し"),
        ("reliving {1}", "{1}、そのことを何度も思い返し"),
    ]
    out = ["# 思考タブの感情の文（tools/thought_templates.py が作る。直すときはスクリプトを直す）"]
    seen = set()
    for en, ja in rows:
        if en in seen:
            continue
        seen.add(en)
        out.append(f"manual\tcore\t{en}\t{ja}")
    OUT.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"{OUT.name}: {len(out) - 1} 件")


if __name__ == "__main__":
    main()
