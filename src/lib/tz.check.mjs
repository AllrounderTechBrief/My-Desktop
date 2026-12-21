// Run: node src/lib/tz.check.mjs   (also try TZ=America/New_York and TZ=Asia/Tokyo; results must not change)
import assert from 'node:assert/strict'
import * as z from './tz.ts'
const D='Europe/Dublin',iso=d=>d.toISOString()
assert.equal(z.offsetMin(Date.UTC(2027,0,15,12),D),0)
assert.equal(z.offsetMin(Date.UTC(2027,6,15,12),D),60)
// spring forward 2027-03-28: clocks 01:00 UTC -> 02:00 local
assert.equal(z.offsetMin(Date.UTC(2027,2,28,0,59),D),0);assert.equal(z.offsetMin(Date.UTC(2027,2,28,1,0),D),60)
assert.equal(iso(z.dayStart('2027-03-28',D)),'2027-03-28T00:00:00.000Z');assert.equal(iso(z.dayStart('2027-03-29',D)),'2027-03-28T23:00:00.000Z')
assert.equal((+z.dayStart('2027-03-29',D)-+z.dayStart('2027-03-28',D))/36e5,23)
assert.equal(iso(z.fromWall('2027-03-28','09:00',D)),'2027-03-28T08:00:00.000Z')
assert.equal(z.hm(z.fromWall('2027-03-28','01:30',D),D),'02:30') // skipped hour moves forward
// fall back 2027-10-31: clocks 02:00 local (01:00 UTC) -> 01:00
assert.equal(z.offsetMin(Date.UTC(2027,9,30,23,59),D),60);assert.equal(z.offsetMin(Date.UTC(2027,9,31,1,0),D),0)
assert.equal((+z.dayStart('2027-11-01',D)-+z.dayStart('2027-10-31',D))/36e5,25)
assert.equal(iso(z.dayStart('2027-11-01',D)),'2027-11-01T00:00:00.000Z')
assert.equal(iso(z.fromWall('2027-10-31','09:00',D)),'2027-10-31T09:00:00.000Z')
assert.equal(z.ymdOf(Date.UTC(2027,9,30,23,30),D),'2027-10-31') // 00:30 BST on the 31st
assert.equal(z.ymdOf(Date.UTC(2027,5,1,23,30),D),'2027-06-02')
assert.equal(z.zoneAbbr(Date.UTC(2027,6,1),D),'GMT+1');assert.equal(z.zoneAbbr(Date.UTC(2027,0,1),D),'GMT')
// round trip across a whole year, every 30 min
for(let t=Date.UTC(2027,0,1);t<Date.UTC(2028,0,1);t+=18e5){const p=z.parts(t,D);const back=z.zonedToUtc(p.y,p.m,p.d,p.h,p.mi,D);if(Math.abs(+back-t)>0&&!(p.m===10&&p.d===31&&p.h===1))assert.fail('round trip '+new Date(t).toISOString())}
// other zones and date maths
assert.equal(z.offsetMin(Date.UTC(2027,0,15),'Asia/Kolkata'),330)
assert.equal(z.addYmd('2027-02-28',1),'2027-03-01');assert.equal(z.addYmd('2027-12-31',1),'2028-01-01')
assert.equal(z.weekStart('2027-03-28'),'2027-03-22');assert.equal(z.dowOf('2027-03-28'),0);assert.equal(z.diffYmd('2027-03-01','2027-03-29'),28)
assert.ok(z.validTz(D)&&!z.validTz('Mars/Base'));assert.equal(z.defaultTz({name:'Cork, IE'}),'Europe/Dublin');assert.ok(z.zoneList().includes(D))
console.log('tz checks passed; system zone',z.systemTz())
