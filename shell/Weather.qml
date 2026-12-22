// Weather from open-meteo.com. Nothing is asked unless `[shell] city` is set.
pragma Singleton
import Quickshell
import QtQuick

Singleton {
    id: weather
    readonly property string city: Theme.city
    property string place: ""
    property int temperature: 0
    property string sky: ""
    property var days: []
    property string error: ""
    readonly property bool ready: days.length > 0

    // WMO weather codes.
    function describe(code) {
        return code === 0 ? "Clear" : code <= 2 ? "Partly cloudy" : code === 3 ? "Overcast" : code <= 48 ? "Fog"
            : code <= 57 ? "Drizzle" : code <= 67 ? "Rain" : code <= 77 ? "Snow" : code <= 82 ? "Showers" : code <= 86 ? "Snow showers" : "Thunderstorm";
    }
    function get(url, done) {
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE) return;
            try {
                if (request.status !== 200) throw new Error("no answer");
                done(JSON.parse(request.responseText));
            } catch (error) {
                weather.error = "Weather: " + error.message;
                again.restart();
            }
        };
        request.open("GET", url);
        request.send();
    }
    function update() {
        const wanted = city;
        if (!wanted) return;
        get("https://geocoding-api.open-meteo.com/v1/search?count=1&name=" + encodeURIComponent(wanted), found => {
            if (wanted !== city) return;
            const at = found.results?.[0];
            if (!at) { error = "Weather: no such city"; return; }
            get(`https://api.open-meteo.com/v1/forecast?latitude=${at.latitude}&longitude=${at.longitude}`
                + "&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=4&timezone=auto", data => {
                if (wanted !== city) return;
                place = at.name;
                temperature = Math.round(data.current.temperature_2m);
                sky = describe(data.current.weather_code);
                days = data.daily.time.map((day, i) => ({
                    name: new Date(day + "T12:00").toLocaleString(Qt.locale("en_US"), "ddd"),
                    sky: describe(data.daily.weather_code[i]),
                    range: Math.round(data.daily.temperature_2m_min[i]) + "…" + Math.round(data.daily.temperature_2m_max[i]) + "°"
                }));
                error = "";
            });
        });
    }
    onCityChanged: { days = []; error = ""; update(); }
    Component.onCompleted: update()
    Timer { interval: 1800000; running: weather.city !== ""; repeat: true; onTriggered: weather.update() }
    Timer { id: again; interval: 60000; onTriggered: weather.update() }
}
