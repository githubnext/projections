import { Module } from '@nestjs/common';
import { RouterModule } from '@nestjs/core';
import { AuditModule, ConsoleModule, UsersModule } from './modules';

@Module({
  imports: [
    RouterModule.register([
      {
        path: 'console',
        module: ConsoleModule,
        children: [{ path: 'users', module: UsersModule }, AuditModule],
      },
    ]),
  ],
})
export class AdminModule {}
