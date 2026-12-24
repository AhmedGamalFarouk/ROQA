# The city list

Cities, countries, regions and time zones: [GeoNames](https://www.geonames.org), licence
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Files of 24 December 2026 from
`https://download.geonames.org/export/dump/`: `cities15000.zip` (unzipped), `admin1CodesASCII.txt`, `countryInfo.txt`
and `timeZones.txt`.

What ROQA changed: names are folded to what people type, codes and scripts other than Latin and Arabic are left out, the
places are rounded to a hundredth of a degree, and the list is packed. "Palestinian Territory" reads "Palestine",
Jerusalem has no country, and four time zones that changed in 2026 are corrected.

To make it again from newer files, put the four `.txt` files in one folder and run this, then run the tests:

    $env:ROQA_GEONAMES = '<folder>'; scripts\cargo.ps1 test --locked rebuild_the_city_list

- `cities.bin`: the packed list (`src/cities.rs`, `search`, describes it).
- `zones.txt`: each time zone and its clock in minutes from UTC, in January and in July.
- `countries.txt`: each country's two letters and name.
