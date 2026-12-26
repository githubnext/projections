from django.apps import AppConfig


class Other(AppConfig):
    name = "store"
    label = 'other'


class StoreConfig(AppConfig):  # the default one
    name = "store"
    label = "shop"
    default = True
