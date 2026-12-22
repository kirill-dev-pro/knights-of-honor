module a_fight;

int main(CArmy *pArmy, long hEnemy)
{
  long res = 0;
  long h;
  if (!pArmy) return 0;
  pArmy->SetStatusID(AS_MARCHING);
  while (res < MSR_ARRIVED)
    res = pArmy->MoveTowardsH(this, hEnemy, pArmy->FightRange(hEnemy), 500, (long *) 0);
  if (res == MSR_ARRIVED)
    pArmy->JoinBattle(hEnemy);
  return 0;
};
