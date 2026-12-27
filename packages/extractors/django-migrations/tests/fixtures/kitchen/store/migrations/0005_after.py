from django.db import migrations, models
from django.contrib.postgres.fields import ArrayField, HStoreField, IntegerRangeField, CICharField
from django.contrib.postgres.search import SearchVectorField
from django.contrib.gis.db import models as gis
from django.contrib.postgres.operations import BtreeGinExtension, TrigramExtension, CreateExtension, UnaccentExtension
from django.contrib.postgres import operations as pgops

PAIRS = [('lat', 1.5), ('lng', -2)]
NAMES = ['a', 'b', 'c']
SKIP = 'b'


class Migration(migrations.Migration):
	dependencies = [('shop', '0004_b')]
	operations = [
		BtreeGinExtension(),
		TrigramExtension(),
		UnaccentExtension(),
		CreateExtension(name='postgis'),
		pgops.CryptoExtension(),
		migrations.CreateModel(name='Place', fields=[
			('id', models.AutoField(primary_key=True)),
			('where', gis.PointField(srid=3857, geography=True)),
			('area', gis.MultiPolygonField()),
			('raster', gis.RasterField()),
			('names', ArrayField(models.CharField(max_length=20), size=3)),
			('grid', ArrayField(ArrayField(models.IntegerField()))),
			('custom_array', ArrayField(base_field=thing())),
			('attrs', HStoreField()),
			('span', IntegerRangeField()),
			('nick', CICharField(max_length=9)),
			('search', SearchVectorField(null=True)),
			('ipv4', models.IPAddressField()),
			('pos', models.PositiveBigIntegerField()),
			('posi', models.PositiveIntegerField()),
			('path', models.FilePathField(path='/tmp')),
			('csv', models.CommaSeparatedIntegerField(max_length=50)),
		]),
		*[migrations.AddField('place', name, models.FloatField(default=value)) for name, value in PAIRS],
		*[migrations.AddField('place', f'n_{n}', models.TextField()) for n in NAMES if n != SKIP if n not in ('c',)],
		*[migrations.AddField('place', n, models.TextField()) for n in NAMES if n in ['b']],
		migrations.AddField('place', 'parent', models.ForeignKey('self', models.CASCADE, null=True)),
		migrations.AddField('place', 'cat', models.OneToOneField('Category', models.CASCADE)),
		migrations.AddField('place', 'cats', models.ManyToManyField('shop.Category', db_constraint=False, db_tablespace='fast')),
	]
