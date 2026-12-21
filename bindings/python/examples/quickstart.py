from nxaitick import Commands, Engine

bars = [(1767225600000 + i * 60_000, 100 + i, 101 + i, 99 + i, 100.5 + i, 10) for i in range(120)]
with Engine() as chart:
    chart.send(Commands().resize(800, 400).set_symbol("DEMO").set_bars(bars, 60_000).add_indicator(1, 14, [14]))
    frame = chart.frame()  # renders, answers MeasureText, renders again
    for op in frame.ops():
        print(type(op).__name__, getattr(op, "text", ""))
