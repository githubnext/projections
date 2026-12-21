import { Module } from '@nestjs/common';
import { CatalogController } from './catalog.controller';
import { LegacyController } from './legacy.controller';

@Module({ controllers: [CatalogController, LegacyController] })
export class StorefrontModule {}
