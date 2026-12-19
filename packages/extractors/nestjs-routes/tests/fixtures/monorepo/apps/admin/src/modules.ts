import { Module } from '@nestjs/common';
import { AuditController } from './audit.controller';
import { ConsoleController } from './console.controller';
import { UsersController } from './users.controller';

@Module({ controllers: [ConsoleController] })
export class ConsoleModule {}

@Module({ controllers: [UsersController] })
export class UsersModule {}

@Module({ controllers: [AuditController, ...extraControllers] })
export class AuditModule {}
